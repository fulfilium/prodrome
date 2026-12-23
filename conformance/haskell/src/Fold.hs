-- | SPEC §6: the folds, over any schema.
--
-- Each fold is one question about one entity: of the writes to a register that
-- joined it by an instant under a policy, which stand? 'reading' answers it,
-- and the rest are projections of it.
module Fold
  ( Schema (..), Order (..), Citation, Entity, Log (..), logOf, readLog, sideOf, beside
  , Moment (..), joined, reading, candidates, conflicts, registersIn, firstRead, overTime, orElse, below
  ) where

import Data.List (nub, sort)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (fromMaybe)
import qualified Data.Set as S
import Data.Text (Text)

import Dag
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
  }

-- | How the writes of a register compare, by the value that each gives.
data Order e
  = Discrete                      -- ^ no two distinct events compare
  | Ordered (e -> e -> Bool)      -- ^ at most; the later writes stand
  | Inflationary (e -> e -> Bool) -- ^ at most; no write falls below another

-- | A field that names an event of a constructor of the schema: the name of the
-- field, the constructor, and the object that it names.
type Citation = (Text, Text, Name)

-- | An entity of one prodrome: the name of its genesis, and its id.
type Entity = (Name, Text)

-- | The writes of a history to each entity, and the order between them.
data Log e r = Log { schema :: Schema e r, ancestry :: Above, streams :: Map Entity [(Name, e)] }

logOf :: Schema e r -> Dag -> [(Name, e)] -> Log e r
logOf s dag written = Log s (above dag) $
  M.fromListWith (flip (++)) [((g, entity s e), [(name, e)]) | (name, e) <- written, Just g <- [rootOf dag name]]

readLog :: Schema e r -> Dag -> Either Why (Log e r)
readLog s dag = logOf s dag <$> traverse (traverse (readAt (events s) "")) (eventsOf dag)

-- | The events of one schema in a graph that holds the events of several. An
-- event of another schema is no event of this one, and it is still part of the
-- order between them.
sideOf :: Schema e r -> Dag -> Log e r
sideOf s dag = logOf s dag [(name, e) | (name, x) <- eventsOf dag, Right e <- [readAt (events s) "" x]]

-- | §4, "Two schemas over one graph": each event is an event of one of the two.
-- An entity of one schema is never an entity of the other.
beside :: Schema e r -> Schema d q -> Schema (Either e d) (Either r q)
beside a b = Schema
  { events = Form (either (write (events a)) (write (events b))) $ \place x ->
      either (const (Right <$> readAt (events b) place x)) (Right . Left) (readAt (events a) place x)
  , entity = either (entity a) (("\0" <>) . entity b), stamped = either (stamped a) (stamped b)
  , asks = either (asks a) (asks b), writing = either (map Left . writing a) (map Right . writing b)
  , order = either (along (either Just (const Nothing)) . order a) (along (either (const Nothing) Just) . order b)
  , called = either (called a) (called b), cites = either (cites a) (cites b) }
  where
    along part = \case
      Discrete -> Discrete
      Ordered atMost -> Ordered (within atMost)
      Inflationary atMost -> Inflationary (within atMost)
      where within atMost x y = fromMaybe False (atMost <$> part x <*> part y)

-- | A reading is taken at an instant, under a policy.
data Moment = Moment { time :: Time, policy :: Policy }

-- | The writes of an entity that joined by the moment.
joined :: Log e r -> Moment -> Entity -> [(Name, e)]
joined l m x = [w | w@(_, e) <- M.findWithDefault [] x (streams l), let (t, who) = stamped (schema l) e
                  , t <= time m, not (asks (schema l) e) || policy m who]

-- | The writes that a register reads. A register reads the greatest values of
-- its frontier, the writes that no later write to it descends from. An
-- inflationary register reads the greatest values of all its writes, each under
-- the least name that carries it.
reading :: Eq r => Log e r -> Moment -> Entity -> r -> [(Name, e)]
reading l m x r = case order (schema l) r of
  Discrete -> heads mine
  Ordered atMost -> greatest atMost (heads mine)
  Inflationary atMost ->
    let top = greatest atMost mine
        same a b = atMost a b && atMost b a
     in [w | w@(name, e) <- top, name == minimum (map fst (heads [v | v <- top, same e (snd v)]))]
  where
    mine = filter (elem r . writing (schema l) . snd) (joined l m x)
    heads = keep (frontier (ancestry l))

greatest :: (e -> e -> Bool) -> [(Name, e)] -> [(Name, e)]
greatest atMost ws = [w | w@(_, e) <- ws, not (or [atMost e v && not (atMost v e) | (_, v) <- ws])]

keep :: ([Name] -> [Name]) -> [(Name, a)] -> [(Name, a)]
keep choose ws = filter ((`S.member` chosen) . fst) ws where chosen = S.fromList (choose (map fst ws))

-- | The distinct events of a reading, in the order of their names. Twins are
-- one candidate.
candidates :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> r -> [e]
candidates l m x r = nub (map snd (reading l m x r))

registersIn :: Ord r => Log e r -> Moment -> Entity -> [r]
registersIn l m x = S.toAscList (S.fromList (concatMap (writing (schema l) . snd) (joined l m x)))

-- | Each register whose reading holds two or more writes, with their names.
conflicts :: Ord r => Log e r -> Moment -> Entity -> [(r, [Name])]
conflicts l m x = [(r, names) | r <- registersIn l m x, let names = sort (map fst (reading l m x r)), length names > 1]

-- | The first writes to a register: those that rest on no other write to it.
-- Before its first write, a register reads as these.
firstRead :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> r -> [e]
firstRead l m x r = nub [e | (name, e) <- mine, not (any (`S.member` M.findWithDefault S.empty name (ancestry l)) (map fst mine))]
  where mine = filter (elem r . writing (schema l) . snd) (joined l m x)

-- | A function of time from what some registers read: a piece at each instant
-- that one of them is written. The head is the value with nothing written.
overTime :: (Eq e, Eq r) => Log e r -> Moment -> Entity -> [r] -> ((r -> [e]) -> Term) -> Term
overTime l m x rs value = piecewise (value (const [])) [Piece t (value (map snd . reading l m { time = t } x)) | t <- S.toAscList instants]
  where instants = S.fromList [fst (stamped (schema l) e) | (_, e) <- joined l m x, any (`elem` rs) (writing (schema l) e)]

orElse :: [a] -> [a] -> [a]
orElse other = \case [] -> other; xs -> xs

-- | The inflationary registers that a write takes below what they read from the
-- writes that it rests on. An append refuses such a write.
below :: Eq r => Schema e r -> e -> [e] -> [r]
below s e beneath =
  [ r | r <- writing s e, Inflationary atMost <- [order s r], not (and [atMost v e | v <- beneath, r `elem` writing s v]) ]
