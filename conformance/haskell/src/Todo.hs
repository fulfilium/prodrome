-- | SPEC §6: the folds of the todo schema.
module Todo
  ( Todos, Seen, Register (..), Writes (..), todos, environment, specs, seenOf, checklists, checklist, flatten
  , costsOf, entriesOf ) where

import Data.Foldable (toList)
import Data.List (nub)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (fromMaybe, isJust, isNothing, listToMaybe, mapMaybe)
import qualified Data.Text as T

import Env
import Event
import Flow
import Fold
import Form (OrEmpty (..))
import Hex (digits)
import Literal (Time)
import Object (Name)
import Term (Conj (..), OffsetBy (..), Term, TodoId (..), absent, flat, leastOf)
import Union

type Todos = Log Event Register

data Register = Content | Spec | State | Cost T.Text | Entry EntryId deriving (Eq, Ord, Show)

-- | What a payload writes. The term that a payload holds is its spec, so no
-- instance names that register. A record without a spec writes none, and the
-- spec before it stays in force.
class Writes p where
  -- | The state that it gives the todo at an instant.
  binding :: Time -> p a -> Maybe Binding
  binding _ _ = Nothing

  -- | The register that it writes beside its state and its spec.
  other :: p a -> Maybe Register
  other _ = Nothing

  -- | Whether a policy is asked about it.
  claims :: p a -> Bool
  claims _ = True

  -- | The short text of the todo that it states.
  said :: p a -> Maybe T.Text
  said _ = Nothing

-- | The text of a @Created@ renders whoever wrote it, as a record does.
instance Writes Created where
  claims _ = False
  said c = if T.null c.text then Nothing else Just c.text
instance Writes Completed where binding t _ = Just (Done t)
instance Writes Cancelled where binding t _ = Just (Dropped t)
instance Writes Reopened where binding _ _ = Just StillOpen
instance Writes Tended
instance Writes SpecRevised
instance Writes CostRevised where other c = let TodoId goal = c.goal in Just (Cost goal)
instance Writes GoalRead
instance Writes EntryRevised where other e = Just (Entry e.entry)
-- | A record renders whoever wrote it.
instance Writes Authored where { other _ = Just Content; claims _ = False }

todos :: Schema Event Register
todos = Schema
  { events = event, entity = (.todo), stamped = \e -> (e.at, e.actor)
  , asks = over @Writes claims . (.payload)
  , writing = \e -> toList (over @Writes other e.payload) ++ [State | isJust (stateOf e)] ++ [Spec | isJust (specOf e)]
  , order = const discrete
  , called = \case Cost goal -> "cost:" <> goal; Entry e -> "entry:" <> digits e; r -> T.toLower (T.pack (show r))
  , cites = const []
  , saying = \e -> (Content,) <$> over @Writes said e.payload }

stateOf :: Event -> Maybe Binding
stateOf e = over @Writes (binding e.at) e.payload

-- | A payload holds one term at most.
specOf :: Event -> Maybe Term
specOf = (.payload) &. toList &. listToMaybe

-- | What somebody saw of a todo, and what each other todo left of it then. A
-- spec that no @GoalRead@ wrote was seen over none.
type Seen = (Term, Map T.Text Leaves)

seenIn :: Event -> Maybe Seen
seenIn e = (, case e.payload of Is GoalRead { over = Over m } -> m; _ -> M.empty) <$> specOf e

-- | §6.1. The candidates of the state, and the tendings.
environment :: Todos -> Moment -> Name -> Env
environment l m g = Env (\t -> unbound (states l m (g, t))) (\t -> distinct (tended (g, t)))
  where
    unbound bs = if bs == [StillOpen] then [] else bs
    tended x = [e.at | (_, e@About {payload = Is Tended}) <- joined l m x]

states :: Todos -> Moment -> Entity -> [Binding]
states l m x = candidates l m x State & mapMaybe stateOf & distinct

-- | §6.2. The candidate specs.
specs :: Todos -> Moment -> Entity -> [Term]
specs l m x = candidates l m x Spec & mapMaybe specOf & nub

-- | The specs in force, each with what it was seen over.
seenOf :: Todos -> Moment -> Entity -> [Seen]
seenOf l m x = candidates l m x Spec & mapMaybe seenIn & nub

-- | The numbers of sub-todos in force: one, or one for each record of a
-- conflict.
checklists :: Todos -> Moment -> Entity -> [Int]
checklists l m x = candidates l m x Content & map itemsOf & nub & orElse [0]

-- | §6.4. The function of a todo: the least over the worlds in force, where a
-- world is a state, a spec and a record. A todo that nothing demands is absent.
flatten :: Todos -> Moment -> Entity -> Term
flatten l m x
  | all isNothing (demands (const [])) = absent
  | otherwise = overTime l m x [State, Spec, Content] $ \now -> leastOf $ concat
      [ case s of StillOpen -> map (fromMaybe absent) (demands now); _ -> [flat 1]
      | s <- now State & mapMaybe stateOf & distinct & orElse [StillOpen] ]
  where
    demands now = [checklist s n | s <- standing now Spec Nothing seenIn, n <- standing now Content 0 itemsOf]
    standing :: Eq a => (Register -> [Event]) -> Register -> a -> (Event -> a) -> [a]
    standing now r none get = now r & orElse (firstRead l m x r) & map get & nub & orElse [none]

itemsOf :: Event -> Int
itemsOf e = case e.payload of Is record -> length (record :: Authored Term).subtodos.given; _ -> 0

-- | The demand of a spec with a number of items to do. Who read a goal over
-- other todos saw it with its items as they were, so these do not move it.
checklist :: Maybe Seen -> Int -> Maybe Term
checklist own n = case own of
  Just (s, seen) | n == 0 || not (null seen) -> Just s
                 | otherwise -> Just (Term (OffsetBy s items))
  Nothing | n == 0 -> Nothing
          | otherwise -> Just items
  where items = Term (Conj (replicate n (flat 0.5)) (-4))

-- | What a todo leaves of each goal that a revision names. Where concurrent
-- revisions stand, it is the greatest number, so the least cost.
costsOf :: Todos -> Moment -> Entity -> Map T.Text Leaves
costsOf l m x = M.fromList
  [ (goal, maximum lefts)
  | r@(Cost goal) <- registersIn l m x
  , lefts@(_ : _) <- [[c.left | About {payload = Is c@CostRevised {}} <- candidates l m x r]] ]

-- | The entries in force, in the order of their ids.
entriesOf :: Todos -> Moment -> Entity -> [EntryRevised Term]
entriesOf l m x =
  [ e | r@(Entry _) <- registersIn l m x, About {payload = Is e@EntryRevised {state = InForce}} <- candidates l m x r ]
