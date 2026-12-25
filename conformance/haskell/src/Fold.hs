-- | SPEC §6: the folds, over any schema.
--
-- Each fold is one question about one entity: of the writes to a register that
-- joined it by an instant under a policy, which stand? 'reading' answers it,
-- and the rest are projections of it.
module Fold
  ( Schema (..), Order (..), discrete, Citation, Entity, Log (..), logOf, readLog, sideOf, beside
  , Moment (..), joined, reading, candidates, conflicts, registersIn, firstRead, overTime, orElse, below
  ) where

import Data.Bifunctor (first)
import Data.List (nub, sort)
import Data.Map (Map)
import qualified Data.Map as M
import qualified Data.Set as S
import Data.Text (Text)

import Dag
import Flow
import Form
import Literal
import Object (Name)
import Standing
import Term (Piece (..), Term, piecewise)

-- | What a schema says of its events @e@ and its registers @r@.
data Schema e r = Schema
  { events :: Form e
  , entity :: e -> Text           -- ^ the todo, or whatever the event is about
  , stamped :: e -> (Time, Text)  -- ^ the instant and the actor
  , asks :: e -> Bool             -- ^ whether a policy is asked: it binds where not
  , writing :: e -> [r]           -- ^ the registers that the event writes
  , order :: r -> Order e
  , called :: r -> Text           -- ^ the name of a register, in a refusal
  , cites :: e -> [Citation]
    -- | The text that the event states for a register that no write of it
    -- states yet (SPEC §6, "The text of a todo").
  , saying :: e -> Maybe (r, Text)
  }

-- | The writes among which a register takes the greatest, and how two writes
-- compare by the value that each gives.
data Order e
  = Latest (AtMost e)       -- ^ of the writes that no later write rests on
  | Inflationary (AtMost e) -- ^ of all writes: no write falls below another

type AtMost e = e -> e -> Bool

-- | The order in which no two writes compare, so each latest write stands.
discrete :: Order e
discrete = Latest \_ _ -> False

-- | A field that names an event of a constructor of the schema: the name of the
-- field, the constructor, and the object that it names.
type Citation = (Text, Text, Name)

-- | An entity of one prodrome: the name of its genesis, and its id.
type Entity = (Name, Text)

-- | The writes of a history to each entity, and the order between them.
data Log e r = Log { schema :: Schema e r, ancestry :: Above, streams :: Map Entity [(Name, e)] }

logOf :: Schema e r -> Dag -> [(Name, e)] -> Log e r
logOf s dag written = Log s (above dag) (M.fromListWith (flip (++)) rows)
  where rows = [((g, s.entity e), [w]) | w@(name, e) <- written, Just g <- [rootOf dag name]]

readLog :: Schema e r -> Dag -> Either Why (Log e r)
readLog s dag = eventsOf dag & traverse (traverse (readAt s.events "")) &> logOf s dag

-- | The events of one schema in a graph that holds the events of several. An
-- event of another schema is no event of this one, and it is still part of the
-- order between them.
sideOf :: Schema e r -> Dag -> Log e r
sideOf s dag = logOf s dag [(name, e) | (name, x) <- eventsOf dag, Right e <- [readAt s.events "" x]]

-- | §4, "Two schemas over one graph": each event is an event of one of the two.
-- An entity of one schema is never an entity of the other.
beside :: Schema e r -> Schema d q -> Schema (Either e d) (Either r q)
beside a b = Schema
  { events = Form (either (write a.events) (write b.events)) \place x ->
      either (const (Right <$> readAt b.events place x)) (Right . Left) (readAt a.events place x)
  , entity = either a.entity (("\0" <>) . b.entity)
  , stamped = either a.stamped b.stamped
  , asks = either a.asks b.asks
  , writing = either (a.writing &.> Left) (b.writing &.> Right)
  , order = either (a.order &. along (either Just (const Nothing))) (b.order &. along (either (const Nothing) Just))
  , called = either a.called b.called
  , cites = either a.cites b.cites
  , saying = either (a.saying &.> first Left) (b.saying &.> first Right)
  }
  where
    along part = \case
      Latest atMost -> Latest (both atMost)
      Inflationary atMost -> Inflationary (both atMost)
      where both atMost x y = Just True == (atMost <$> part x <*> part y)

-- | A reading is taken at an instant, under a policy.
data Moment = Moment { time :: Time, policy :: Policy }

-- | The writes of an entity that joined by the moment.
joined :: Log e r -> Moment -> Entity -> [(Name, e)]
joined l m x = M.findWithDefault [] x l.streams & filter (snd &. counts)
  where counts e = let (t, who) = l.schema.stamped e in t <= m.time && (not (l.schema.asks e) || m.policy who)

-- | The writes of an entity to one register.
writesTo :: Eq r => Log e r -> Moment -> Entity -> r -> [(Name, e)]
writesTo l m x r = joined l m x & filter (snd &. l.schema.writing &. elem r)

-- | The writes that a register reads. A register reads the greatest values of
-- its frontier, the writes that no later write to it descends from. An
-- inflationary register reads the greatest values of all its writes, each under
-- the least name that carries it.
reading :: Eq r => Log e r -> Moment -> Entity -> r -> [(Name, e)]
reading l m x r = case l.schema.order r of
  Latest atMost -> writesTo l m x r & latest & greatest atMost
  Inflationary atMost -> filter carries top
    where
      top = writesTo l m x r & greatest atMost
      carries (name, e) = name == minimum (map fst (latest (filter (snd &. same e) top)))
      same a b = atMost a b && atMost b a
  where
    latest ws = filter (fst &. (`S.member` heads)) ws
      where heads = S.fromList (frontier l.ancestry (map fst ws))

-- | The writes that no other is strictly above.
greatest :: AtMost e -> [(Name, e)] -> [(Name, e)]
greatest atMost ws = [w | w@(_, e) <- ws, not (any (e `isBelow`) (map snd ws))]
  where e `isBelow` v = atMost e v && not (atMost v e)

-- | The distinct events of a reading, in the order of their names. Twins are
-- one candidate.
candidates :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> r -> [e]
candidates l m x r = reading l m x r & map snd & nub

registersIn :: Ord r => Log e r -> Moment -> Entity -> [r]
registersIn l m x = joined l m x & concatMap (snd &. l.schema.writing) & distinct

-- | Each register with two or more writes to name, with their names: the writes
-- that it reads or, where it reads none, for each text of the latest writes that
-- state one for it, the first of them by name.
conflicts :: Ord r => Log e r -> Moment -> Entity -> [(r, [Name])]
conflicts l m x = [(r, names) | r <- distinct (registersIn l m x <> map (fst . snd) said), names@(_ : _ : _) <- [against r]]
  where
    said = [(name, s) | (name, e) <- joined l m x, Just s <- [l.schema.saying e]]
    against r = sort if null held then M.elems texts else held
      where
        held = map fst (reading l m x r)
        stating = [(name, t) | (name, (r', t)) <- said, r' == r]
        latest = S.fromList (frontier l.ancestry (map fst stating))
        texts = M.fromListWith min [(t, name) | (name, t) <- stating, S.member name latest]

-- | The first writes to a register: those that rest on no other write to it.
-- Before its first write, a register reads as these.
firstRead :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> r -> [e]
firstRead l m x r = nub [e | (name, e) <- mine, S.disjoint names (M.findWithDefault S.empty name l.ancestry)]
  where mine = writesTo l m x r
        names = S.fromList (map fst mine)

-- | A function of time from what some registers read: a piece at each instant
-- that one of them is written. The head is the value with nothing written.
overTime :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> [r] -> ((r -> [e]) -> Term) -> Term
overTime l m x rs value = piecewise (value (const [])) [Piece t (value (at t)) | t <- distinct instants]
  where
    at t = reading l m { time = t } x &.> snd
    instants = [fst (l.schema.stamped e) | r <- rs, (_, e) <- writesTo l m x r]

orElse :: [a] -> [a] -> [a]
orElse other = \case [] -> other; xs -> xs

-- | The inflationary registers that a write takes below what they read from the
-- writes that it rests on. An append refuses such a write.
below :: Eq r => Schema e r -> e -> [e] -> [r]
below s e beneath =
  [ r | r <- s.writing e, Inflationary atMost <- [s.order r]
      , not (all (`atMost` e) (filter (s.writing &. elem r) beneath)) ]
