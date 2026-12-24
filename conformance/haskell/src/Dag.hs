-- | SPEC §3: the graph of objects. It is a set of objects under their names,
-- with the order "rests on", and union is the merge of two stores.
module Dag
  ( Dag, history, historyWith, tipsOf, linear, causal, Above, above, beneath, frontier
  , rootOf, eventsOf
  ) where

import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import Data.Set (Set)
import qualified Data.Set as S
import qualified Data.Text as T

import Flow
import Literal
import Object

type Dag = Map Name Object

-- | The largest set of the objects that holds the parents of each member, and
-- each group whole or not at all.
historyWith :: [[Name]] -> Dag -> Dag
historyWith groups dag
  | M.size whole == M.size dag = dag
  | otherwise = historyWith groups whole
  where
    whole = M.filterWithKey (\name o -> all (`M.member` dag) (parentsOf o ++ beside name)) dag
    beside name = concat (filter (name `elem`) groups)

history :: Dag -> Dag
history = historyWith []

-- | The objects of the history that no object of it names as a parent.
tipsOf :: Dag -> [Name]
tipsOf dag = S.toAscList (M.keysSet held S.\\ foldMap (S.fromList . parentsOf) held)
  where held = history dag

-- | Kahn's algorithm over the parents: of the objects whose parents are all
-- placed, the least name comes next.
linear :: Dag -> Either Why [Name]
linear dag = go (M.keysSet (M.filter (== 0) parents)) parents
  where
    parents = M.map (parentsOf &. length) dag
    children = M.fromListWith (++) [(p, [name]) | (name, o) <- M.toList dag, p <- parentsOf o]

    go ready waiting = case S.minView ready of
      Just (name, rest) -> (name :) <$> go (rest <> S.fromList (filter free next)) waiting'
        where
          next = M.findWithDefault [] name children
          waiting' = foldr (M.adjust (subtract 1)) (M.delete name waiting) next
          free child = waiting' M.! child == 0
      Nothing
        | M.null waiting -> Right []
        | otherwise -> Left (T.pack (show (M.size waiting)) <>
            " objects have a missing parent or rest on themselves")

-- | The proper ancestors of each object of a history. It is lazy: each entry
-- is the union of its parents' entries.
type Above = Map Name (Set Name)

above :: Dag -> Above
above dag = whole
  where whole = dag & M.map (parentsOf &. foldMap \p -> S.insert p (beneath whole p))

-- | All that one object rests on.
beneath :: Above -> Name -> Set Name
beneath up name = M.findWithDefault S.empty name up

-- | Kahn's algorithm over a set of objects alone: of the members that rest on no
-- member still to be placed, the least name comes next.
causal :: Above -> [Name] -> [Name]
causal up = S.fromList &. go
  where
    go left = case filter (beneath up &. S.disjoint left) (S.toAscList left) of
      n : _ -> n : go (S.delete n left)
      [] -> []

-- | The members that no other member descends from. This is the one merge: a
-- register's writes, the heads of an entity and the deps of a write are each
-- the frontier of a set.
frontier :: Above -> [Name] -> [Name]
frontier up names = filter (`S.notMember` foldMap (beneath up) names) names

-- | The genesis of an object. The legacy objects are one prodrome, named by the
-- least of their roots. A signature lies in the prodrome of what it signs.
rootOf :: Dag -> Name -> Maybe Name
rootOf dag name = M.lookup name dag >>= prodromeOf &. \case
  Itself -> Just name
  With signed -> rootOf dag signed
  Legacy -> legacy
  Of genesis
    | maybe False isLegacyRoot (M.lookup genesis dag) -> legacy
    | otherwise -> Just genesis
  where legacy = listToMaybe (M.keys (M.filter isLegacyRoot dag))

-- | The events of a graph, under the names of the objects that hold them.
eventsOf :: Dag -> [(Name, Literal)]
eventsOf = M.mapMaybe eventOf &. M.toList
