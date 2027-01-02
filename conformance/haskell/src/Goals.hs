-- | SPEC §7.6, "The facts of a store" and "A set of stores": the plan that the
-- todos of some prodromes state.
module Goals
  ( Goals (..), goals, Group (..), groupIn, reading, roots, objective, priceOf, pricesByRoot
  , courseIn
  ) where

import Data.Foldable (toList)
import Data.List.NonEmpty (NonEmpty (..))
import Data.List (nub, sortOn)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (catMaybes, mapMaybe)
import qualified Data.Set as S
import Data.Text (Text)

import Body (expand)
import Dag
import Definition (bodiesOf, definitions)
import Env
import Flow
import Fold hiding (reading)
import Link
import Literal (Time)
import Meaning
import Object (Name)
import Plan hiding (Seen)
import qualified Plan
import Term
import Todo (Seen, checklist, checklists, costsOf, seenOf, todos)
import Union (type (:<))
import View hiding (Reading (..))
import qualified View as V

-- | A mean of other todos, each with its weight and its offset.
data Group = Group { members :: [(Weight, Delta, Node)], rule :: Exponent } deriving (Eq, Show)

-- | What the todos of a set of prodromes state. Each todo is a group or a
-- situation.
data Goals = Goals
  { groups :: Map Node Group
  , facts :: Map Node Situation
  , works :: Map Node Fulfillment
  , priced :: S.Set Node }

goals :: Integer -> Map Text Name -> Dag -> Moment -> Goals
goals limit named dag m = Goals
  { groups = grouped
  , facts = M.mapWithKey situation (M.withoutKeys rows (M.keysSet grouped) & M.filterWithKey counted)
  , works = M.map (\(x, row) -> fulfillment x (settledAs row)) rows
  , priced = M.keysSet (M.filter (not . S.null) holding) <> (M.keysSet (M.filterWithKey counted waiting) `S.difference` held) }
  where
    l = sideOf todos dag
    stores = storesOf limit named dag l m
    rows = M.fromList [(node e, (x, e)) | (x, e) <- zip (M.keys (streams l)) (entries limit named dag m)]
    -- A todo is open where each candidate of its state is (§6.4, item 1).
    open = M.filter (snd &. settledAs &. (== StillOpen)) rows
    grouped = M.mapMaybeWithKey (\n _ -> groupIn stores (fst n) (pieceAt (time m) (functionOf stores n))) open
    waiting = M.withoutKeys open (M.keysSet grouped)
    -- An open todo whose function does not link is not counted.
    counted n (_, row) = M.notMember n open || case V.value row of V.Reads _ _ -> True; V.Unlinked _ -> False

    costs = M.map (fst &. costsOf l m &. M.map toRational) rows
    -- The open goals that each open todo costs something.
    holding = M.mapWithKey (\(g, _) lefts ->
      S.fromList [(g, s) | (s, c) <- M.toList lefts, c < 1, M.member (g, s) waiting]) (M.intersection costs waiting)
    held = S.unions (M.elems holding)
    costing = M.fromListWith (<>)
      [((g, s), M.singleton (g, a) c) | ((g, a), lefts) <- M.toList costs, (s, c) <- M.toList lefts, c < 1]

    situation n (x, _)
      | M.notMember n open = Settled
      | M.notMember n costing && all (null . snd) seen = Own (readAt stores n)
      | otherwise = Goal readings (M.findWithDefault M.empty n costing)
      where
        seen = seenOf l m x
        readings = case seen of
          [] -> [Plan.Seen (readAt stores n) M.empty]
          [one] -> [Plan.Seen (readAt stores n) (overOf one)]
          _ -> [ Plan.Seen (readIn (envIn stores (fst n)) (linkTerm stores (fst n) (expanded x u))) (overOf s)
               | s <- seen, u <- catMaybes (checklist (Just s) <$> checklists l m x) ]
        overOf :: Seen -> Map Node Rational
        overOf = snd &. M.mapKeys (fst n,) &. M.map toRational

    fulfillment x = \case
      StillOpen -> Waiting courses
      Done _ -> Complete
      Dropped _ -> GivenUp courses
      where courses = mapMaybe (fst &. expanded x &. courseIn stores (fst (nodeOf dag x))) (seenOf l m x)
    expanded (g, _) = expand (bodiesOf (sideOf definitions dag) g) limit

-- | The latest settlement of a todo, or open where it has none.
settledAs :: V.Entry -> Binding
settledAs row = case sortOn fst [(t, o) | o <- outcome row, t <- settledAt o] of
  [] -> StillOpen
  found -> snd (last found)
  where settledAt = \case Done t -> [t]; Dropped t -> [t]; StillOpen -> []

-- | The course that a spec of a todo of a prodrome is, or nothing where the
-- spec is none (§7.6): a decay, the least of a number and a decay, or a
-- recurrence.
courseIn :: Stores -> Home -> Expanded -> Maybe Course
courseIn stores g spec = case spec of
  Term Decay { endDate = ends } -> Just (Falls ends own)
  Term (Least (Term (Flat _) :| [Term Decay { endDate = ends }])) -> Just (Falls ends own)
  Term (Recur (TodoId y) _ _ _) -> Just (Rhythm \pass -> readIn (tendedOnceMore y pass) linked)
  _ -> Nothing
  where
    linked = linkTerm stores g spec
    known = envIn stores g
    own = readIn known linked
    tendedOnceMore y pass = known { tendings = \x -> distinct ([t | Just t <- [pass], x == y] ++ tendings known x) }

-- | What a node reads. A node that does not link reads no value.
readAt :: Stores -> Node -> Time -> Value
readAt stores n = readIn (envIn stores (fst n)) (link stores n)

readIn :: Env -> Linked -> Time -> Value
readIn known linked t = case standingAt linked t of Closed f -> meaning known f t; _ -> Nothing

pieceAt :: Piecewise :< fs => Time -> Tree fs -> Tree fs
pieceAt t = \case Term (Piecewise h (Rising ps)) -> maybe h (.term) (lastBy (.at) t ps); f -> f

-- * Groups

-- | A mean over references to distinct todos, each bare or under an offset in
-- [0, 1].
groupIn :: Stores -> Home -> Expanded -> Maybe Group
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
      Term (RefIn (TodoId s) (Segment x)) -> Just (genesisOf stores s, x)
      _ -> Nothing

-- | The reading of a node: the level of a situation, or the mean of the members
-- of a group. A group that is its own member reads no value in its own place.
reading :: Goals -> Node -> (Node -> Time -> Value) -> Time -> Value
reading gs top levels t = go S.empty top
  where
    go above' n
      | S.member n above' = Nothing
      | otherwise = case M.lookup n (groups gs) of
          Just (Group ms p) -> powerMean p
            [(toRational w, offset (toRational d) <$> go (S.insert n above') k) | (w, d, k) <- ms]
          Nothing -> levels n t

-- | The groups of a prodrome that no group of the prodrome names. The root is
-- the one such group.
roots :: Goals -> Home -> [Node]
roots gs g = [n | n <- M.keys own, n `notElem` [k | Group ms _ <- M.elems own, (_, _, k) <- ms]]
  where own = M.filterWithKey (\n _ -> fst n == g) (groups gs)

-- * Prices

objective :: Goals -> Node -> Objective
objective gs top = Objective (facts gs) (works gs) (reading gs top)

-- | The price of a todo that has one.
priceOf :: Double -> Goals -> Time -> Node -> Node -> Maybe Rational
priceOf p gs now top x
  | S.member x (priced gs) = Just (price p (objective gs top) now M.empty [x])
  | otherwise = Nothing

-- | The price of each todo against the root of its own prodrome.
pricesByRoot :: Double -> Goals -> Time -> Map Node Rational
pricesByRoot p gs now = priced gs & M.fromSet one & M.mapMaybe id
  where one x = case roots gs (fst x) of [top] -> priceOf p gs now top x; _ -> Nothing
