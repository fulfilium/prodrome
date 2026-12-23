-- | SPEC §6: the folds of the todo schema.
module Todo
  ( Todos, Register (..), todos, environment, specs, flatten, effectsOf, entriesOf ) where

import Data.List (nub, sort)
import Data.Maybe (fromMaybe, isJust, isNothing, mapMaybe)
import qualified Data.Text as T

import Env
import Event
import Fold
import Object (Name)
import Term (Conj (..), OffsetBy (..), Term, Tree (Term), absent, flat, leastOf)

type Todos = Log Event Register

data Register = Content | Spec | State | Moves | Entry Name deriving (Eq, Ord, Show)

-- | The registers that an event writes. A record without a spec writes no
-- spec, so the spec before it stays in force.
registersOf :: Event -> [Register]
registersOf = \case
  Created {} -> []
  Completed {} -> [State]
  Cancelled {} -> [State]
  Reopened {} -> [State]
  Tended {} -> []
  SpecRevised {} -> [Spec]
  EffectsRevised {} -> [Moves]
  EntryRevised {entry = e} -> [Entry e]
  Authored {ownSpec = s} -> Content : [Spec | isJust s]

-- | A policy is asked about every event but a record, which renders whoever
-- wrote it.
todos :: Schema Event Register
todos = Schema
  { events = event, entity = todo, stamped = \e -> (at e, actor e)
  , asks = \case Authored {} -> False; _ -> True
  , writing = registersOf, order = const Discrete
  , called = T.toLower . T.pack . show, cites = const [] }

-- | §6.1. The candidates of the state, and the tendings.
environment :: Todos -> Moment -> Name -> Env
environment l m g = Env (\t -> unbound (states l m (g, t))) (\t -> sort (nub [at e | (_, e@Tended {}) <- joined l m (g, t)]))
  where unbound bs = if bs == [StillOpen] then [] else bs

states :: Todos -> Moment -> Entity -> [Binding]
states l m x = sort (nub (map binding (candidates l m x State)))

binding :: Event -> Binding
binding = \case Completed {at = t} -> Done t; Cancelled {at = t} -> Dropped t; _ -> StillOpen

-- | §6.2. The candidate specs.
specs :: Todos -> Moment -> Entity -> [Term]
specs l m x = nub (mapMaybe specOf (candidates l m x Spec))

specOf :: Event -> Maybe Term
specOf = \case SpecRevised {spec = s} -> Just s; Authored {ownSpec = s} -> s; _ -> Nothing

-- | §6.4. The function of a todo: the least over the worlds in force, where a
-- world is a state, a spec and a record. A todo that nothing demands is absent.
flatten :: Todos -> Moment -> Entity -> Term
flatten l m x
  | all isNothing (demands (const [])) = absent
  | otherwise = overTime l m x [State, Spec, Content] $ \now -> leastOf $ concat
      [ case s of StillOpen -> map (fromMaybe absent) (demands now); _ -> [flat 1]
      | s <- orElse [StillOpen] (sort (nub (map binding (now State)))) ]
  where
    demands now = [checklist s n | s <- standing now Spec Nothing specOf, n <- standing now Content 0 (length . subtodos)]
    standing :: Eq a => (Register -> [Event]) -> Register -> a -> (Event -> a) -> [a]
    standing now r none get = orElse [none] (nub (map get (orElse (firstRead l m x r) (now r))))

-- | The demand of a spec with a number of items to do.
checklist :: Maybe Term -> Int -> Maybe Term
checklist own 0 = own
checklist own n = Just (maybe items (\s -> Term (OffsetBy s items)) own)
  where items = Term (Conj (replicate n (flat 0.5)) (-4))

-- | The effects that each candidate gives. A todo without a revision moves
-- nothing.
effectsOf :: Todos -> Moment -> Entity -> [Effects]
effectsOf l m x = orElse [Open []] [f | EffectsRevised {moved = f} <- candidates l m x Moves]

-- | The entries in force, in the order of their ids.
entriesOf :: Todos -> Moment -> Entity -> [Event]
entriesOf l m x =
  [ e | r@(Entry _) <- registersIn l m x, e@EntryRevised {state = InForce} <- candidates l m x r ]
