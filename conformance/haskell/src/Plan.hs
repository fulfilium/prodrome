-- | SPEC §7.6, the kernel: the level of a situation under a plan, the value of
-- a plan, the price of a todo, and the gaps.
--
-- The level of a goal is a product. 'account' gives its factors, and 'level'
-- multiplies them, so a level is its account by construction (law 257).
module Plan
  ( Course (..), Fulfillment (..), fulfilled, translate
  , Situation (..), Seen (..), Objective (..), Plan
  , Account (..), account, level, Moved (..), moved
  , days, value, price, Gap (..), gaps
  ) where

import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (fromMaybe, mapMaybe)
import qualified Data.Set as S

import Flow
import Link (Node)
import Literal (Time, day)
import Meaning
import Term (Decay (..), Delta (..), Flat (..), Offset (..), Start (..), Term, Tree (Term), Unit (..), flat)

-- * Fulfillments

-- | How the fulfillment of a todo moves with time while nobody does the todo: a
-- fall to a deadline, or a rhythm, given one tending more.
data Course = Falls Time (Time -> Value) | Rhythm (Maybe Time -> Time -> Value)

-- | The state of a todo, with its courses where it is not done.
data Fulfillment = Complete | GivenUp [Course] | Waiting [Course]

-- | How much of a todo is done at an instant, where a plan does it at some
-- instant.
progress :: Fulfillment -> Maybe Time -> Time -> Rational
progress state done t = case state of
  Complete -> 1
  GivenUp cs -> least 0 Nothing cs
  Waiting cs -> least (if past then 1 else 0) done cs
  where
    past = maybe False (<= t) done
    least none at = map (reads' at) &. \case [] -> none; xs -> minimum xs
    reads' at = \case
      Falls _ f | past -> 1
                | otherwise -> fromMaybe 0 (f t)
      Rhythm f -> fromMaybe 0 (f at t)

-- | The own state of a todo under the offset of its importance.
translate :: Term -> Maybe Term
translate = \case
  Term (Flat (Unit p)) -> Just (Term (Offset (Delta p) (flat 0)))
  Term (Decay (Start s) (Unit e) ends lead start) | e <= s && e < 1 ->
    Just (Term (Offset (Delta e) (Term (Decay (Start ((s - e) / (1 - e))) 0 ends lead start))))
  _ -> Nothing

-- * Situations

-- | A todo that is not open, an open todo that nothing holds down, or a goal
-- with its concurrent readings and with what each todo leaves of it.
data Situation = Settled | Own (Time -> Value) | Goal [Seen] (Map Node Rational)

-- | What somebody saw of a goal, and what each todo left of it then.
data Seen = Seen { saw :: Time -> Value, over :: Map Node Rational }

-- | A tree over situations, as a function of their levels.
data Objective = Objective
  { situations :: Map Node Situation
  , progressing :: Map Node Fulfillment
  , tree :: (Node -> Time -> Value) -> Time -> Value }

-- | The day after now on which each todo is done.
type Plan = Map Node Integer

doneAt :: Time -> Plan -> Node -> Maybe Time
doneAt now plan a = M.lookup a plan &> \k -> now + k * day

fulfilled :: Objective -> Time -> Plan -> Node -> Time -> Rational
fulfilled o now plan a t = maybe 0 (\w -> progress w (doneAt now plan a) t) (M.lookup a (progressing o))

-- * The level

-- | The level with every open todo done, and what each open todo leaves of it.
data Account = Account { whole :: Rational, factors :: Map Node Rational } deriving (Eq, Show)

level :: Objective -> Time -> Plan -> Node -> Time -> Value
level o now plan s t = account o now plan s t &> \a -> whole a * product (factors a)

account :: Objective -> Time -> Plan -> Node -> Time -> Maybe Account
account o now plan s t = M.lookup s (situations o) >>= \case
  _ | maybe False (<= t) (doneAt now plan s) -> alone 1
  Settled -> alone 1
  Own f -> f t >>= alone
  Goal seen costs -> case mapMaybe full seen of
    [] -> Nothing
    levels -> Just (Account (min 1 (minimum levels)) (M.mapWithKey leaves open))
    where
      (given, open) = M.partitionWithKey (\a _ -> isGivenUp a) costs
      full r = saw r t &> \x -> atLeast x * product (M.mapWithKey leaves given) / product (M.union (over r) known)
      -- The todos that some reading holds, each with the greatest number.
      known = M.unionsWith max (map over seen)
  where
    alone x = Just (Account x M.empty)
    leaves a c = c + (1 - c) * fulfilled o now plan a t
    isGivenUp a = case M.lookup a (progressing o) of Just (GivenUp _) -> True; _ -> False

-- | What a todo does for a goal that it holds down: the level of the goal now,
-- with the todo done, and where the course of the todo has run out.
data Moved = Moved { now' :: Value, done' :: Value, missed :: Value } deriving (Eq, Show)

-- | Nothing where the situation is no goal that the todo holds down.
moved :: Objective -> Time -> Node -> Node -> Maybe Moved
moved o now a s = case M.lookup s (situations o) of
  Just (Goal _ costs) | Just c <- M.lookup a costs, c < 1 -> Just Moved
    { now' = at o M.empty
    , done' = at o (M.singleton a 0)
    , missed = case M.lookup a (progressing o) of
        Just (Waiting cs@(_ : _)) -> at o { progressing = M.insert a (Waiting (map ranOut cs)) (progressing o) } M.empty
        _ -> Nothing }
  _ -> Nothing
  where
    at o' plan = level o' now plan s now
    -- No decay that a person writes falls for a hundred years.
    ranOut = \case
      Falls ends f -> Falls ends (const (f (now + late)))
      Rhythm f -> Rhythm (\pass _ -> f pass (now + late))
    late = 36525 * day

-- * Values and prices

-- | The days that a value reads.
days :: [Integer]
days = [0, 1, 2, 4, 8, 16, 32]

-- | The value of a function of time: the weighted power mean of its readings.
valueOf :: Double -> Time -> (Time -> Value) -> Value
valueOf p now f = powerMeanFrom 0 p [(weight d, f (now + d * day)) | d <- days]
  where weight d = toRational (0.1 ** (fromInteger d / 32) :: Double)

value :: Double -> Objective -> Time -> Plan -> Value
value p o now plan = valueOf p now (tree o (level o now plan))

-- | The price of some todos together: the value of the plan over its value with
-- each of them done now.
price :: Double -> Objective -> Time -> Plan -> [Node] -> Rational
price p o now plan xs = case (value p o now plan, value p o now (M.fromSet (const 0) (S.fromList xs) <> plan)) of
  (Just v, Just best) | best > 0 -> v / best
  _ -> 1

-- * The gaps

-- | Where a tree needs work that nobody wrote. No pull stands for a value that
-- a rise takes above 0, which has no quotient.
data Gap = Gap { pull :: Maybe Rational, cover :: Rational } deriving (Eq, Show)

gaps :: Double -> Rational -> Objective -> Time -> Plan -> Map Node Gap
gaps p step o now plan = M.mapWithKey gap (situations o)
  where
    here = level o now plan
    before = valueOf p now (tree o here)
    gap s state = case here s now of
      Nothing -> Gap (Just 1) 0
      Just l -> Gap pulled (max 0 (min 1 ((best - l) / step)))
        where
          rise = min 1 (l + step) / atLeast l
          risen n t = if n == s then min 1 . (* rise) <$> here n t else here n t
          pulled = case (before, valueOf p now (tree o risen)) of
            (Just v, Just v') | v == v' -> Just 1
                              | v == 0 -> Nothing
                              | otherwise -> Just (v' / v)
            _ -> Just 1
          best = case state of
            Goal _ _ -> maybe l whole (account o now plan s now)
            _ -> 1
