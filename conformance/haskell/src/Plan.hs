-- | SPEC §7.6, the kernel: the level of a situation under a plan, the value of
-- a plan, the price of an action, and the gaps.
--
-- A level is a fold over what happens to the situation. 'account' is that fold
-- with its intermediate values, so a level is the end of its account by
-- construction (law 257).
module Plan
  ( Course (..), Answer (..), answer, reads_, progress, due, translate
  , Situation (..), Action (..), Doing (..), Objective (..), Plan
  , Account (..), Change (..), Cause (..), account, level, share
  , days, value, price, Gap (..), gaps
  ) where

import Data.List (nub, sortOn)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (fromMaybe, listToMaybe)
import qualified Data.Set as S
import Data.Text (Text)

import Env (nothingBound)
import Event (Bound (..), Effects (..), Level, Move (..), Outcome (..), Portion)
import Flow
import Link (Node)
import Literal (Span, Time, day)
import Meaning
import Term (Delta (..), Decay (..), Flat (..), LeadUp (..), Length (..), Offset (..), Start (..), Term, Tree (Term), Unit (..), flat)

-- * Courses

-- | What a situation reads by itself. A course that can be missed keeps, after
-- its deadline, what it read there.
data Course = Lasting (Time -> Value) | Missable (Time -> Value) Time

data Answer = Ongoing Value | Missed Value deriving (Eq, Show)

answer :: Course -> Time -> Answer
answer (Lasting f) t = Ongoing (f t)
answer (Missable f ends) t = if t <= ends then Ongoing (f t) else Missed (f ends)

reads_ :: Course -> Time -> Value
reads_ c t = case answer c t of Ongoing x -> x; Missed x -> x

progress :: Double -> Course
progress f = Lasting (meaning nothingBound (flat (Unit f)))

due :: Time -> Span -> Course
due ends lead = Missable (meaning nothingBound (Term (Decay 0.98 0 ends (LeadUp (Length lead)) Nothing))) ends

-- | The own state of a todo under the offset of its importance.
translate :: Term -> Maybe Term
translate = \case
  Term (Flat (Unit p)) -> Just (Term (Offset (Delta p) (flat 0)))
  Term (Decay (Start s) (Unit e) ends lead start) | e <= s && e < 1 ->
    Just (Term (Offset (Delta e) (Term (Decay (Start ((s - e) / (1 - e))) 0 ends lead start))))
  _ -> Nothing

-- * Situations and actions

-- | A fact with a level: its course, and the instant at which someone last
-- stated it.
data Situation = Situation { course :: Course, judgment :: Maybe Time }

-- | What doing a todo does to other todos of its own store, and how the todo is
-- done.
data Action = Action { effects :: Effects, doing :: Doing }

-- | Not yet done and done once; done at an instant; closed without being done;
-- or done again and again, with the reading of the function given one pass more.
data Doing = Pending | DoneAt Time | Abandoned | Recurs (Maybe Time -> Time -> Value)

-- | A tree over situations, as a function of their levels.
data Objective = Objective
  { situations :: Map Node Situation
  , actions :: Map Node Action
  , tree :: (Node -> Time -> Value) -> Time -> Value }

-- | The day after now on which each action is done.
type Plan = Map Node Integer

-- | How much of a move holds: all of it, nothing, or its likelihood where the
-- draws are averaged.
type World = Node -> Move -> Rational

everyMove :: World
everyMove _ _ = 1

-- * The level

data Account = Account { start :: Value, changes :: [Change] } deriving (Eq, Show)
data Change = Change { by :: Node, cause :: Cause, after :: Value } deriving (Eq, Show)
data Cause = WasDone Time | WentPast Time | Recurred deriving (Eq, Show)

-- | An event, with its place in the order: its instant, then the floors, the
-- shares, and the costs and missed levels.
data Happening = Happening { place :: (Time, Int), what :: (Node, Cause), does :: Value -> Value }

level :: Objective -> Time -> Plan -> World -> Node -> Time -> Value
level o now plan world s t = last (start a : map after (changes a))
  where a = account o now plan world s t

account :: Objective -> Time -> Plan -> World -> Node -> Time -> Account
account o now plan world s@(home, name) t = case M.lookup s (situations o) of
  Nothing -> Account Nothing []
  Just (Situation c judged) -> Account b (changed b (happened ++ recurred))
    where
      b = reads_ c t
      movers = [ (a, act, m, miss) | (a@(g, _), act) <- M.toList (actions o), g == home
                                   , Just (m, miss) <- [moveOn name (effects act)] ]
      events = sortOn place [e | (a, act, m, miss) <- movers, e <- happenings a act m miss, fst (place e) <= t]
      folded = scanl (&) b (map does events)
      happened = zip (map what events) (drop 1 folded)

      factors = [(a, f) | (a, act, m, _) <- movers, Just f <- [factor a act m], f /= 1]
      recurred = zip [(a, Recurred) | (a, _) <- factors] (map snd factors & scanl (*) 1 & drop 1 &> closed)
      closed r = Just (max 0 (1 - (1 - fromMaybe 0 (last folded)) * r))

      happenings a act m miss =
        [ Happening (i, rank m.bound) (a, WasDone i) (partly held (apply m.bound))
        | held > 0, not (isState a act m), (i, True) <- doneAt ]
        ++ [ Happening (ends, 2) (a, WentPast ends) (partly missing (fmap (min (toRational low))))
           | Just (ends, low) <- [miss], ends < t, isAfter ends, null doneAt || held < 1 ]
        where
          held = world a m
          missing = if null doneAt then 1 else 1 - held
          -- Each instant at which the action is done in time, and whether the
          -- judgment leaves it to count. What the plan does always counts.
          doneAt = [(i, True) | i <- planned a] ++ [(i, isAfter i) | DoneAt i <- [doing act]] & filter (fst &. inTime act)

      isAfter i = maybe True (< i) judged

      -- A share of an action that recurs is a state and not an event. An action
      -- that moves itself is done once, whatever its function.
      isState a act m = case (m.bound, doing act) of (Closes _, Recurs _) -> a /= s; _ -> False

      factor a act m = case (m.bound, doing act) of
        (Closes c, Recurs f) | a /= s -> Just (mix (world a m) (factorAt Nothing) (factorAt pass))
          where
            phi = maybe 0 (fulfilled Nothing) judged
            fulfilled p i = fromMaybe 0 (f p i)
            pass = listToMaybe (filter (inTime act) (planned a))
            factorAt p | toRational c * phi == 1 = 1
                       | otherwise = (1 - toRational c * fulfilled p t) / (1 - toRational c * phi)
        _ -> Nothing

      planned a = [now + k * day | Just k <- [M.lookup a plan]]

-- | The changes among the levels that a fold passes.
changed :: Value -> [((Node, Cause), Value)] -> [Change]
changed l = \case
  [] -> []
  ((a, why), l') : rest | l' == l -> changed l rest
                        | otherwise -> Change a why l' : changed l' rest

rank :: Bound -> Int
rank = \case AtLeast _ -> 0; Closes _ -> 1; AtMost _ -> 2

-- | A gain reads no value as 0. A cost takes it as the identity of the least. A
-- missed deadline is no move: it gives no number to a situation without one.
apply :: Bound -> Value -> Value
apply = \case
  AtLeast d -> Just . max (toRational d) . fromMaybe 0
  Closes c -> \l -> Just (1 - (1 - fromMaybe 0 l) * (1 - toRational c))
  AtMost d -> atMost d

atMost :: Level -> Value -> Value
atMost d = Just . maybe (toRational d) (min (toRational d))

-- | The mean of the level before a change and the level after it.
partly :: Rational -> (Value -> Value) -> Value -> Value
partly w f l = if w == 1 then f l else mix w (fromMaybe 0 l) <$> f l

mix :: Rational -> Rational -> Rational -> Rational
mix w x y = x + w * (y - x)

-- | The move of an action on a situation, and what a miss does to it.
moveOn :: Text -> Effects -> Maybe (Move, Maybe (Time, Level))
moveOn s = \case
  Open ms -> (, Nothing) <$> M.lookup s ms
  Due ends ms -> (\m -> (m.done, Just (ends, m.missed))) <$> M.lookup s ms

inTime :: Action -> Time -> Bool
inTime act i = case effects act of Open _ -> True; Due ends _ -> i <= ends

-- | The share with which a link takes a situation from its level now to a level
-- that a person says, where @phi@ is what the judgment counts as done.
share :: Rational -> Rational -> Rational -> Maybe Rational
share phi l d
  | d <= l || phi == 1 = Nothing
  | otherwise = Just ((d - l) / ((1 - l) - phi * (1 - d)))

-- * Values and prices

-- | The days that a value reads.
days :: [Integer]
days = [0, 1, 2, 4, 8, 16, 32]

-- | The value of a function of time: the weighted power mean of its readings.
valueOf :: Double -> Time -> (Time -> Value) -> Value
valueOf p now f = powerMeanFrom 0 p [(weight d, f (now + d * day)) | d <- days]
  where weight d = toRational (0.1 ** (fromInteger d / 32) :: Double)

value :: Double -> Objective -> Time -> Plan -> World -> Value
value p o now plan world = valueOf p now (tree o (level o now plan world))

-- | The worlds of an action: a weight, and the least likelihood that holds.
worldsOf :: Action -> [(Rational, Portion)]
worldsOf act = zip weights (2 : qs) & filter (fst &. (> 0))
  where qs = moves &> (.likelihood) & distinct & reverse
        weights = zipWith (-) (1 : map toRational qs) (map toRational qs ++ [0])
        moves = case effects act of Open ms -> M.elems ms; Due _ ms -> map (.done) (M.elems ms)

-- | The price of some actions together: the value of the plan over the expected
-- value with each of them done now.
price :: Double -> Objective -> Time -> Plan -> [Node] -> Rational
price p o now plan xs = case (value p o now plan everyMove, sum <$> traverse weighed worlds) of
  (Just v, Just e) | e > 0 -> v / e
  _ -> 1
  where
    worlds = traverse (\x -> [(x, w, q) | (w, q) <- maybe [(1, 0)] worldsOf (M.lookup x (actions o))]) (nub xs)
    plan' = M.fromSet (const 0) (S.fromList xs) <> plan
    weighed world = (product [w | (_, w, _) <- world] *) <$> value p o now plan' (holds world)
    holds world a m = if and [m.likelihood >= q | (x, _, q) <- world, x == a] then 1 else 0

-- * The gaps

-- | Where a tree needs work that nobody wrote. No pull stands for a value that
-- a rise takes above 0, which has no quotient.
data Gap = Gap { pull :: Maybe Rational, cover :: Rational } deriving (Eq, Show)

gaps :: Double -> Rational -> Objective -> Time -> Plan -> Map Node Gap
gaps p step o now plan = M.mapWithKey gap (situations o)
  where
    here = level o now plan everyMove
    whole = valueOf p now (tree o here)
    gap s _ = case here s now of
      Nothing -> Gap (Just 1) 0
      Just l -> Gap pulled (max 0 (min 1 ((expected - l) / step)))
        where
          to = min 1 (l + step)
          left = if to == 1 then 0 else (1 - to) / (1 - l)
          risen n t = if n == s && t >= now then (\x -> 1 - (1 - x) * left) <$> here n t else here n t
          pulled = case (whole, valueOf p now (tree o risen)) of
            (Just v, Just v') | v == v' -> Just 1
                              | v == 0 -> Nothing
                              | otherwise -> Just (v' / v)
            _ -> Just 1
          expected = level o now (M.fromSet (const 0) new <> plan) averaged s now & fromMaybe l
    -- Each action that the plan does not do now, and that can be done now.
    new = S.fromList [a | (a, act) <- M.toList (actions o), M.lookup a plan /= Just 0, inTime act now, open (doing act)]
    open = \case Pending -> True; Recurs _ -> True; _ -> False
    averaged a m | S.member a new = case m.bound of AtMost _ -> 0; _ -> toRational m.likelihood
                 | otherwise = 1
