-- | The question @list@ of a store, asked again with what the last reading kept.
-- The definition ("View", "Link", "Meaning") does all the reading. This module
-- gives a name to each part of the answer, and the names decide which parts the
-- definition computes again.
--
-- The meaning of a todo is a function of time, and a function has no table. The
-- kept value is therefore a 'Reading': the meaning at one instant. The instant
-- is a part of each name.
module Again (Tables (..), noTables, list) where

import Control.Monad.Trans.State.Strict
import Data.Graph (flattenSCC, stronglyConnComp)
import Data.List (sort, sortOn)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Body (limitByDefault)
import Dag
import Definition (definitions)
import Event
import Flow
import Fold
import Form
import Hex
import Kept
import Link
import Literal
import Object (Name)
import Standing (everything)
import Term
import Todo (Todos, todos)
import View (Reading (..), storesOf, valueAt)

data Tables = Tables
  { events :: Table Name (Maybe Event)  -- ^ by the name of the object
  , mentions :: Table Text [Node]       -- ^ the nodes in a todo's function, by the todo's own name
  , readings :: Table (Name, Node) Reading
  }

noTables :: Tables
noTables = Tables M.empty M.empty M.empty

-- | The rows of @list@ at an instant, in its order, and the tables for the next
-- reading. The policy is 'everything', and a name of a store is its genesis.
list :: Time -> Dag -> Tables -> ([(Node, Reading)], Tables)
list now dag tables = (inOrder rows, Tables events' mentions' readings')
  where
    (written, events') = runState (traverse readEvent (eventsOf dag)) tables.events
    readEvent (name, x) = (name,) <$> remember fst (snd &. readAt todos.events "" &. orNothing &. pure) (name, x)
    orNothing = either (const Nothing) Just

    l = logOf todos dag [(name, e) | (name, Just e) <- written]
    stores = storesOf limitByDefault M.empty dag l (Moment now everything)
    own = ownName now dag l stores
    held = M.fromList [((homeIn stores g, x), ()) | (g, x) <- M.keys l.streams]

    (found, mentions') = runState (M.traverseWithKey (\x _ -> mentioned x) held) tables.mentions
    mentioned = remember own (\x -> pure (mentionsIn stores (fst x) (functionOf stores x)))

    named = namesOf own found
    (rows, readings') = runState (traverse row (M.keys found)) tables.readings
    row x = (x,) <$> remember (\y -> (named M.! y, y)) (\y -> pure (valueAt stores y now)) x

-- | The order of 'View.inListOrder', for a row in place of an entry.
inOrder :: [(Node, Reading)] -> [(Node, Reading)]
inOrder = sortOn \case (x, Reads (Just v) _) -> (0 :: Int, v, x); (x, _) -> (1, 0, x)

-- | The nodes that a function names in one of its pieces.
mentionsIn :: Stores -> Home -> Expanded -> [Node]
mentionsIn stores home = distinct . cata \case
  Is (Ref (TodoId x)) -> [(home, x)]
  Is (RefIn (TodoId s) (Segment x)) -> [(genesisOf stores s, x)]
  l@(Is (After (EventName x) _ _ _ _)) -> (home, x) : concat l
  l@(Is (Recur (TodoId x) _ _ _)) -> (home, x) : concat l
  l -> concat l

-- | The own name of a node: the instant and the names of the objects that the
-- node's function and state come from. These are its writes and the definitions
-- under each root of its home. An object's name commits to its past, so the
-- names cover the order of the writes too.
--
-- The length comes before the id, because an id that a term names can hold any
-- character.
ownName :: Time -> Dag -> Todos -> Stores -> Node -> Text
ownName now dag l stores = \(home, x) -> T.unwords
  ( T.pack (show now) : maybe "-" digits home : T.pack (show (T.length x)) : x
  : concat [M.findWithDefault "" g defined : namesIn (M.lookup (g, x) l.streams) | g <- M.findWithDefault [] home roots] )
  where
    roots = M.fromListWith (flip (++)) [(homeIn stores g, [g]) | g <- distinct (map fst (M.keys l.streams))]
    defined = digits . sha256 . T.concat <$>
      M.fromListWith (flip (++)) [(g, namesIn (Just ds)) | ((g, _), ds) <- M.toList (sideOf definitions dag).streams]
    namesIn = foldMap (map (digits . fst))

homeIn :: Stores -> Name -> Home
homeIn stores g = if M.member (Just g) stores.prodromes then Just g else Nothing

-- | The name of each node: the hash of its own name and of the names of the
-- nodes that it mentions. Mentions can form a loop, so the nodes of a loop get
-- one name together. A node outside the store has no mentions.
namesOf :: (Node -> Text) -> Map Node [Node] -> Map Node Name
namesOf own found = named
  where
    named = M.fromList [(x, name) | loop <- loops, let xs = flattenSCC loop; name = nameOf xs, x <- xs]
    loops = stronglyConnComp [(x, x, ys) | (x, ys) <- M.toList (M.union found outside)]
    outside = M.fromList [(y, []) | ys <- M.elems found, y <- ys]
    nameOf xs = sha256 (T.unlines (map own (sort xs) ++ map digits (distinct
      [named M.! y | x <- xs, y <- M.findWithDefault [] x found, y `notElem` xs])))
