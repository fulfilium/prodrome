-- | SPEC §3: the graph of objects. It is a set of objects under their names,
-- with the order "rests on", and union is the merge of two stores.
module Dag
  ( Dag, history, historyWith, tipsOf, linear, causal, above, Above, frontier, rootOf, eventsOf
  ) where

import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (listToMaybe, mapMaybe)
import Data.Set (Set)
import qualified Data.Set as S
import qualified Data.Text as T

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
    whole = M.filterWithKey (\name o -> all (`M.member` dag) (parentsOf o ++ concat [g | g <- groups, name `elem` g])) dag

history :: Dag -> Dag
history = historyWith []

-- | The objects of the history that no object of it names as a parent.
tipsOf :: Dag -> [Name]
tipsOf dag = S.toAscList (M.keysSet held S.\\ S.fromList (concatMap parentsOf held)) where held = history dag

-- | Kahn's algorithm over the parents: of the objects whose parents are all
-- placed, the least name comes next.
linear :: Dag -> Either Why [Name]
linear dag = go (M.keysSet (M.filter (null . parentsOf) dag)) (M.map (length . parentsOf) dag)
  where
    children = M.fromListWith (++) [(p, [name]) | (name, o) <- M.toList dag, p <- parentsOf o]
    go ready waiting = case S.minView ready of
      Nothing | M.null waiting -> Right []
              | otherwise -> Left (T.pack (show (M.size waiting) ++ " objects have a missing parent or rest on themselves"))
      Just (name, rest) ->
        let next = M.findWithDefault [] name children
            waiting' = foldr (M.adjust (subtract 1)) (M.delete name waiting) next
         in (name :) <$> go (foldr S.insert rest [c | c <- next, waiting' M.! c == 0]) waiting'

-- | The proper ancestors of each object of a history. It is lazy: each entry
-- is the union of its parents' entries.
type Above = Map Name (Set Name)

above :: Dag -> Above
above dag = whole
  where whole = M.map (\o -> S.unions [S.insert p (M.findWithDefault S.empty p whole) | p <- parentsOf o]) dag

-- | Kahn's algorithm over a set of objects alone: of the members that rest on no
-- member still to be placed, the least name comes next.
causal :: Above -> [Name] -> [Name]
causal up = go . S.fromList
  where
    go left = case [n | n <- S.toAscList left, S.disjoint left (M.findWithDefault S.empty n up)] of
      n : _ -> n : go (S.delete n left)
      [] -> []

-- | The members that no other member descends from. This is the one merge: a
-- register's writes, the heads of an entity and the deps of a write are each
-- the frontier of a set.
frontier :: Above -> [Name] -> [Name]
frontier up names = filter (`S.notMember` beneath) names
  where beneath = S.unions [M.findWithDefault S.empty n up | n <- names]

-- | The genesis of an object. The legacy objects are one prodrome, named by the
-- least of their roots. A signature lies in the prodrome of what it signs.
rootOf :: Dag -> Name -> Maybe Name
rootOf dag name = M.lookup name dag >>= \case
  Genesis {} -> Just name
  Signed o _ _ -> rootOf dag o
  Sealed {} -> legacy
  Woven {} -> legacy
  o | Just (Sealed Nothing _) <- M.lookup (genesis o) dag -> legacy
    | otherwise -> Just (genesis o)
  where legacy = listToMaybe [n | (n, Sealed Nothing _) <- M.toAscList dag]

-- | The events of a graph, under the names of the objects that hold them.
eventsOf :: Dag -> [(Name, Literal)]
eventsOf dag = mapMaybe (\(n, o) -> (,) n <$> eventOf o) (M.toList dag)
