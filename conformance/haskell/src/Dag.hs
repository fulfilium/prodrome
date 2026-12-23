-- | SPEC §3: the graph of objects. It is a set of objects under their names,
-- with the order "rests on", and union is the merge of two stores.
module Dag
  ( Dag, history, tipsOf, linear, above, Above, frontier, rootOf, eventsOf
  ) where

import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (mapMaybe)
import Data.Set (Set)
import qualified Data.Set as S
import qualified Data.Text as T

import Literal
import Object

type Dag = Map Name Object

-- | The objects whose ancestors are all held.
history :: Dag -> Dag
history dag
  | M.size whole == M.size dag = dag
  | otherwise = history whole
  where whole = M.filter (all (`M.member` dag) . parentsOf) dag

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

-- | The members that no other member descends from. This is the one merge: a
-- register's writes, the heads of an entity and the deps of a write are each
-- the frontier of a set.
frontier :: Above -> [Name] -> [Name]
frontier up names = filter (`S.notMember` beneath) names
  where beneath = S.unions [M.findWithDefault S.empty n up | n <- names]

-- | The genesis of an object of a history. The legacy objects are one
-- prodrome, named by the least of their roots.
rootOf :: Dag -> Name -> Name
rootOf dag name = case dag M.! name of
  Genesis {} -> name
  Signed o _ _ -> rootOf dag o
  Sealed {} -> legacy
  Woven {} -> legacy
  o -> genesis o
  where legacy = minimum [n | (n, Sealed Nothing _) <- M.toList dag]

-- | The events of a graph, under the names of the objects that hold them.
eventsOf :: Dag -> [(Name, Literal)]
eventsOf dag = mapMaybe (\(n, o) -> (,) n <$> eventOf o) (M.toList dag)
