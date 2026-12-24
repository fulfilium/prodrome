-- | SPEC §7.6, "The facts of a store" and "A set of stores": the plan that the
-- todos of some prodromes state.
module Goals (Goals (..), goals, Group (..), groupIn, reading, roots, objective, priceOf, pricesByRoot, targets) where

import Data.Foldable (toList)
import Data.List (insertBy, nub, sortOn)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (listToMaybe, mapMaybe)
import Data.Ord (Down (..), comparing)
import qualified Data.Set as S
import Data.Text (Text)

import Dag
import Env
import Event (Bound (AtLeast), Effects (..), Event (at), Move (..), Outcome (..))
import Fold hiding (reading)
import Link
import Literal (Time)
import Meaning
import Object (Name)
import Plan
import Term
import Todo (Register (Spec), effectsOf, todos)
import View hiding (Reading (..))
import qualified View as V

-- | A mean of other todos, each with its weight and its offset.
data Group = Group { members :: [(Weight, Delta, Node)], rule :: Exponent } deriving (Eq, Show)

-- | What the todos of a set of prodromes state. Each todo is a group or a
-- situation. A todo that acts has one action for each candidate of its effects.
data Goals = Goals
  { groups :: Map Node Group
  , facts :: Map Node Situation
  , works :: Map Node [Action]
  , priced :: S.Set Node }          -- ^ the open todos that act

goals :: Integer -> Map Text Name -> Dag -> Moment -> Goals
goals limit named dag m = Goals grouped (M.mapWithKey situation alone) acting (S.intersection (M.keysSet acting) (M.keysSet open))
  where
    l = sideOf todos dag
    stores = storesOf limit named dag l m
    rows = M.fromList [(node e, (x, e)) | (x, e) <- zip (M.keys (streams l)) (entries limit named dag m)]
    -- A todo is open where each candidate of its state is (§6.4, item 1).
    open = M.filter (all (== StillOpen) . outcome . snd) rows
    -- An open todo whose function does not link is not counted.
    alone = M.filterWithKey (\n (_, row) -> M.notMember n grouped && (M.notMember n open || links (V.value row))) rows
    links = \case V.Reads _ _ -> True; V.Unlinked _ -> False

    grouped = M.mapMaybeWithKey (\n _ -> groupIn stores (fst n) (inForce n)) open
    functionOf (g, x) = M.findWithDefault absent x (functions (prodromes stores M.! g))
    inForce = pieceAt (time m) . functionOf

    situation n (x, row)
      | M.member n open = Situation (courseOf n) (Just (maximum (orElse [begun row] (map at (candidates l m x Spec)))))
      | otherwise = Situation (progress 1) Nothing

    -- A function that is a decay is due at its end, so its course can be missed
    -- (QUESTIONS.md, "The course of a todo with a deadline").
    courseOf n = maybe Lasting (flip Missable) (dueAt (functionOf n)) (readAt stores n)

    stated = M.map (\(x, _) -> effectsOf l m x) rows
    moved = S.fromList [(g, s) | ((g, _), fs) <- M.toList (M.intersection stated open), s <- concatMap targets fs]
    acting = M.mapMaybeWithKey act (M.withoutKeys rows (M.keysSet grouped))
    act n@(g, x) (_, row)
      | all (null . targets) does = Nothing
      | otherwise = (\how -> [Action (keeping (\s -> M.member (g, s) (M.intersection open alone)) f) how | f <- does]) <$> settled
      where
        does = (if M.member n (M.intersection open alone) && S.notMember n moved then map (raising x (functionOf n)) else id) (stated M.! n)
        settled = case sortOn (Down . fst) [(t, o) | o <- outcome row, t <- settledAt o] of
          _ | M.member n open -> Just (if recurs (inForce n) then Recurs (\pass -> readAt (tended n pass) n) else Pending)
          (_, Done t) : _ -> Just (DoneAt t)
          (_, Dropped t) : _ | Due ends _ : _ <- stated M.! n, t > ends -> Just Abandoned
          _ -> Nothing
        settledAt = \case Done t -> [t]; Dropped t -> [t]; StillOpen -> []
    recurs = \case Term (Recur {}) -> True; _ -> False

    -- The stores in which someone tends a todo once more.
    tended (g, x) pass = stores { prodromes = M.adjust (\p -> p { env = more (env p) }) g (prodromes stores) }
      where more e = e { tendings = \y -> S.toList (S.union (S.fromList [t | Just t <- [pass], y == x]) (S.fromList (tendings e y))) }

-- | What a node reads. A node that does not link reads no value.
readAt :: Stores -> Node -> Time -> Value
readAt stores n t = case valueAt stores n t of V.Reads x _ -> x; V.Unlinked _ -> Nothing

pieceAt :: Time -> Expanded -> Expanded
pieceAt t = \case Term (Piecewise h (Rising ps)) -> maybe h (.term) (lastBy (.at) t ps); f -> f

targets :: Effects -> [Text]
targets = \case Open ms -> map fst ms; Due _ ms -> map fst ms

keeping :: (Text -> Bool) -> Effects -> Effects
keeping p = \case Open ms -> Open (filter (p . fst) ms); Due ends ms -> Due ends (filter (p . fst) ms)

-- | The instant at which a function is due.
dueAt :: Expanded -> Maybe Time
dueAt = \case Term (Decay {endDate = ends}) -> Just ends; _ -> Nothing

-- | The effects of a todo that also raises itself to 1. A todo whose effects
-- move no todo has the deadline of its course.
raising :: Text -> Expanded -> Effects -> Effects
raising x own' = \case
  e | null (targets e), Just ends <- dueAt own' -> Due ends [(x, Outcome done1 1)]
  Due _ [] -> Open [(x, done1)]
  Open ms -> Open (put done1 ms)
  Due ends ms -> Due ends (put (Outcome done1 1) ms)
  where done1 = Move (AtLeast 1) 1
        put :: a -> [(Text, a)] -> [(Text, a)]
        put a = insertBy (comparing fst) (x, a)

-- * Groups

-- | A mean over references to distinct todos, each bare or under an offset in
-- [0, 1].
groupIn :: Stores -> Name -> Expanded -> Maybe Group
groupIn stores home = \case
  Term (Mean ms p) -> do
    found <- traverse (\(Member w u) -> (\(d, n) -> (w, d, n)) <$> part u) (toList ms)
    let nodes = [n | (_, _, n) <- found]
    if nub nodes == nodes then Just (Group found p) else Nothing
  _ -> Nothing
  where
    part = \case
      Term (Offset d v) | d >= 0 -> (,) d <$> named v
      u -> (,) 0 <$> named u
    named = \case
      Term (Ref (TodoId x)) -> Just (home, x)
      Term (RefIn (TodoId s) (Segment x)) -> Just (M.findWithDefault s s (names stores), x)
      _ -> Nothing

-- | The reading of a node: the level of a situation, or the mean of the members
-- of a group. A group that is its own member reads no value in its own place.
reading :: Goals -> Node -> (Node -> Time -> Value) -> Time -> Value
reading gs top levels t = go S.empty top
  where
    go above' n
      | S.member n above' = Nothing
      | otherwise = case M.lookup n (groups gs) of
          Just (Group ms p) -> powerMean p [(toRational w, offset (toRational d) <$> go (S.insert n above') k) | (w, d, k) <- ms]
          Nothing -> levels n t

-- | The groups of a prodrome that no group of the prodrome names. The root is
-- the one such group.
roots :: Goals -> Name -> [Node]
roots gs g = [n | n <- M.keys own, n `notElem` [k | Group ms _ <- M.elems own, (_, _, k) <- ms]]
  where own = M.filterWithKey (\n _ -> fst n == g) (groups gs)

-- * Prices

-- | The objective of a node, with one effect of a todo in force and the first
-- candidate of each other.
objective :: Goals -> Node -> Objective
objective gs top = Objective (facts gs) (M.mapMaybe listToMaybe (works gs)) (reading gs top)

-- | The price of an open todo that acts: the least over its candidates.
priceOf :: Double -> Goals -> Time -> Node -> Node -> Maybe Rational
priceOf p gs now top x
  | S.member x (priced gs) = Just (minimum [price p o { actions = M.insert x a (actions o) } now M.empty [x] | a <- works gs M.! x])
  | otherwise = Nothing
  where o = objective gs top

-- | The price of each todo against the root of its own prodrome.
pricesByRoot :: Double -> Goals -> Time -> Map Node Rational
pricesByRoot p gs now = M.fromList (mapMaybe one (S.toList (priced gs)))
  where one x = case roots gs (fst x) of [top] -> (,) x <$> priceOf p gs now top x; _ -> Nothing
