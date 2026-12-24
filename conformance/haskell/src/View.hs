-- | SPEC §6, item 7: the entry, which is the row of one todo in a view.
--
-- A view composes the folds with the links. Each field of an entry is one of
-- them at one entity.
module View
  ( Entry (..), Reading (..), Confidence (..), storesOf, entries, inListOrder, exists, valueAt, inForceOf, kindOf, claimedAs
  ) where

import Data.List (nub, sort, sortOn)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Dag
import Definition (bodiesOf, definitions)
import Env
import Event
import Flow
import Fold
import Link
import Literal
import Meaning
import Object (Name, Object (Genesis))
import Standing
import Term (Term)
import Todo hiding (Entry)

data Entry = Entry
  { node :: Node
  , outcome :: [Binding]          -- ^ one, or the candidates of a conflict
  , claim :: Maybe [Binding]      -- ^ what every writer says, where its kinds differ
  , function :: Term
  , value :: Reading
  , content :: [Name]             -- ^ the candidate records
  , conflicting :: [(Register, [Name])]
  , stream :: [Name]              -- ^ every write to the todo, in causal order
  , begun :: Time
  , confidence :: Confidence
  } deriving (Eq, Show)

-- | A number or no value, with the path of the loop that a node on one has; or
-- what keeps the node from linking.
data Reading = Reads Value (Maybe [Step]) | Unlinked Missing deriving (Eq, Show)

-- | Whether the policy refuses a claim, and whether it does not confirm a
-- record that the entry shows.
data Confidence = Confidence { refusesClaim :: Bool, unconfirmed :: Bool } deriving (Eq, Show)

-- | A todo as a node of a link. A legacy chain has no genesis, so its nodes have
-- the empty name.
nodeOf :: Dag -> Entity -> Node
nodeOf dag (g, t) = case M.lookup g dag of
  Just (Genesis _ _) -> (g, t)
  _ -> ("", t)

-- | The functions of every prodrome of a graph, as they stand at a moment.
storesOf :: Integer -> Map Text Name -> Dag -> Todos -> Moment -> Stores
storesOf limit named dag l m = Stores prodromes' named
  where
    prodromes' = M.fromListWith joinIds [(fst (nodeOf dag x), one x) | x <- M.keys (streams l)]
    defined = sideOf definitions dag
    one x@(g, t) = prodrome limit (bodiesOf defined g) (environment l m g) (M.singleton t (flatten l m x))
    joinIds a b = a { functions = M.union (functions a) (functions b) }

-- | A row for each todo that an event is about.
entries :: Integer -> Map Text Name -> Dag -> Moment -> [Entry]
entries limit named dag m = map entry (M.toList (streams l))
  where
    l = sideOf todos dag
    stores = storesOf limit named dag l m
    entry (x@(g, t), writes) = Entry
      { node = nodeOf dag x
      , outcome = states m
      , claim = if kinds (states m) == kinds claimed then Nothing else Just claimed
      , function = flatten l m x
      , value = valueAt stores (nodeOf dag x) (time m)
      , content = records
      , conflicting = conflicts l m x
      , stream = causal (ancestry l) (map fst writes)
      , begun = minimum [e.at | (_, e) <- writes]
      , confidence = Confidence (kinds (states m) /= kinds claimed) (or doubted)
      }
      where
        states m' = orElse [StillOpen] (bindings (environment l m' g) t)
        claimed = states m { policy = everything }
        records = reading l m x Content &> fst & sort
        doubted = [not (policy m e.actor) | (name, e) <- writes, name `elem` records]
        kinds = map kindOf &. distinct

-- | What a node reads at an instant.
valueAt :: Stores -> Node -> Time -> Reading
valueAt stores x@(g, _) s = case standingAt (link stores x) s of
  Closed t -> Reads (meaning (envIn stores g) t s) Nothing
  OnLoop -> Reads Nothing (loopPath stores x s)
  Unknown missing -> Unlinked missing

-- | The references in force of a node's function at an instant: the first steps
-- of its walk, or what the set lacks.
inForceOf :: Stores -> Node -> Time -> [Either Lack Node]
inForceOf stores (g, x) s = nub [to <$> r | Just f <- [M.lookup g (prodromes stores) >>= functions &. M.lookup x]
                                         , r <- steps stores g s f]

-- | The words for what every writer says. A row holds no word for the claim
-- that a todo is only open.
claimedAs :: [Binding] -> Text
claimedAs = map kindOf &. \case ["open"] -> ""; kinds -> T.intercalate "|" kinds

-- | The word for a state.
kindOf :: Binding -> Text
kindOf = \case StillOpen -> "open"; Done _ -> "completed"; Dropped _ -> "cancelled"

-- | Ascending in value, then the rows without a number, each by its node.
inListOrder :: [Entry] -> [Entry]
inListOrder = sortOn (\e -> case value e of Reads (Just v) _ -> (0 :: Int, v, node e); _ -> (1, 0, node e))

-- | A todo exists from the instant of its first event of any kind.
exists :: Time -> Entry -> Bool
exists t e = begun e <= t
