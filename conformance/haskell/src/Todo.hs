-- | SPEC §6: the folds of the todo schema.
module Todo
  ( Todos, Register (..), todos, environment, specs, flatten, effectsOf, entriesOf ) where

import Data.List (nub, sort)
import Data.Maybe (fromMaybe, isJust, isNothing, mapMaybe)
import qualified Data.Map as M
import qualified Data.Set as S

import Env
import Event
import Fold
import Object (Name)
import Term (Piece (..), Term, TermF (Conj, Least, OffsetBy), absent, flat, piecewise)
import qualified Term as T (Term (Term))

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
  , writing = registersOf, order = const Discrete }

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

-- | §6.4. The function of a todo: a piece at each instant a write is dated,
-- each the least over the worlds in force there.
flatten :: Todos -> Moment -> Entity -> Term
flatten l m x
  | all isNothing (demands firstSpecs firstItems) = absent
  | otherwise = piecewise (worst (demands firstSpecs firstItems)) [Piece t (inForce t) | t <- moments]
  where
    moments = S.toAscList (S.fromList [at e | r <- [State, Spec, Content], (_, e) <- writesTo r])
    writesTo r = filter (elem r . registersOf . snd) (joined l m x)
    firstSpecs = orElse [Nothing] (nub (map (specOf . snd) (first Spec)))
    firstItems = orElse [0] (nub (map (itemsOf . snd) (first Content)))
    first r = keep (\names -> [n | n <- names, not (any (`S.member` M.findWithDefault S.empty n (ancestry l)) names)]) (writesTo r)
    inForce t = worst $ concat
      [ case s of StillOpen -> demands ownSpecs items; _ -> [Just (flat 1)]
      | s <- orElse [StillOpen] (states l now x) ]
      where
        now = m { time = t }
        ownSpecs = orElse firstSpecs (map Just (specs l now x))
        items = orElse firstItems (nub (map itemsOf (candidates l now x Content)))
    demands ss ns = [checklist s n | s <- ss, n <- ns]
    itemsOf = length . subtodos
    worst terms = case nub (map (fromMaybe absent) terms) of [one] -> one; several -> T.Term (Least several)

orElse :: [a] -> [a] -> [a]
orElse other = \case [] -> other; xs -> xs

-- | The demand of a spec with a number of items to do.
checklist :: Maybe Term -> Int -> Maybe Term
checklist own 0 = own
checklist own n = Just (maybe items (\s -> T.Term (OffsetBy s items)) own)
  where items = T.Term (Conj (replicate n (flat 0.5)) (-4))

-- | The effects that each candidate gives. A todo without a revision moves
-- nothing.
effectsOf :: Todos -> Moment -> Entity -> [Effects]
effectsOf l m x = orElse [Open []] (nub [f | EffectsRevised {moved = f} <- candidates l m x Moves])

-- | The entries in force, in the order of their ids.
entriesOf :: Todos -> Moment -> Entity -> [Event]
entriesOf l m x =
  [ e | r@(Entry _) <- registersIn l m x, e@EntryRevised {state = InForce} <- candidates l m x r ]
