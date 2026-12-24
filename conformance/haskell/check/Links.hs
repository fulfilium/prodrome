{-# LANGUAGE NoFieldSelectors #-}
-- | @link.py@, @loops.py@, @snapshot.py@ and @define.py@ (SPEC §7.2, §7.3 and
-- §7.5): references between todos, and calls of definitions.
module Links (links, loops, snapshots, defines) where

import Data.Bifunctor (first)
import Data.Either (isLeft)
import Data.Foldable (traverse_)
import Data.List (nub, sort)
import qualified Data.Map as M
import Data.Maybe (isJust, listToMaybe)
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Body (expand, limitByDefault, says)
import Dag
import Definition (Defined, bodiesIn, bodyHash, definitions)
import Env (nothingBound)
import Event (Event, SpecRevised (..), about)
import Flow
import Fold
import Form
import Hex
import Link hiding (Snapshot, snapshot)
import qualified Link
import Literal
import Meaning (meaning)
import Object
import Standing
import Store hiding (snapshot)
import Term (Closed, Term, asTerm)
import Terms (Sample (..), samples)
import Todo (Todos, todos)
import Union
import Vector
import View

-- | A place of a check: a name, and an instant.
at' :: Text -> Time -> Text
at' name t = name <> " at " <> render (DateTime t)

-- * References (§7.2)

data Links = Links { specs :: [Spec], env :: [State], cases :: [LinkCase] }
  deriving (Generic, Written)

data Spec = Spec { todo :: Text, term :: Print Term } deriving (Generic, Written)

data LinkCase = LinkCase
  { term :: Print Term
  , standings :: [Stretch]
  , samples :: [Sample]
  , path :: Maybe LoopPath
  } deriving (Generic, Written)

data Stretch = Stretch
  { at :: Maybe Time
  , standing :: Text
  , linked :: Maybe (Print Closed)
  , unknown :: [Text]
  }
  deriving (Eq, Show, Generic, Written)

data LoopPath = LoopPath { todo :: Text, at :: Time, steps :: [LoopStep] }
  deriving (Generic, Written)

data LoopStep = LoopStep { to :: Text, read :: Text } deriving (Eq, Show, Generic, Written)

links :: Literal -> Check
links = rows @Links "link.py" \file ->
  let env = statesOf file.env
      specs = M.fromList [(x, t) | Spec x (Print t) <- file.specs]
      stores = Stores (M.singleton Nothing (prodrome limitByDefault M.empty env specs)) M.empty
      one LinkCase { term = Print t, standings, samples = given, path } = concat
        [ expect place standings (map stretch found)
        , samples place given \now -> case standingAt found now of
            Closed u -> meaning env u now
            _ -> Nothing
        , concat
            [ expect (place <> ": path") (Just steps) (map (stepOf Nothing) <$> loopPath stores (Nothing, x) now)
            | Just (LoopPath x now steps) <- [path] ]
        ]
        where
          place = T.take 60 (printed form t)
          found = linkTerm stores Nothing (expand M.empty limitByDefault t)
   in concatMap one file.cases

stretch :: (Maybe Time, Standing) -> Stretch
stretch (start, standing) = case standing of
  Closed t -> Stretch start "term" (Just (Print t)) []
  OnLoop -> Stretch start "loop" Nothing []
  Unknown why -> Stretch start "unknown" Nothing (map snd why.nodes)

-- | A step of a path, as a reader in a prodrome names it.
stepOf :: Home -> Step -> LoopStep
stepOf home (Step x how) = LoopStep (nodeName home x) case how of
  SameInstant -> "same-instant"
  Moved -> "moved"

-- * Loops between stores

newtype Loops = Loops { cases :: [LoopCase] } deriving (Generic) deriving anyclass (Written)

data LoopCase = LoopCase { name :: Text, stores :: [LoopStore], readings :: [LoopReading] }
  deriving (Generic, Written)

data LoopStore = LoopStore
  { label :: Text
  , genesis :: Home
  , name :: Maybe Text
  , events :: [LoopEvent]
  } deriving (Generic, Written)

-- | An event, and the place in the list of the event before it.
data LoopEvent = LoopEvent { event :: Print Literal, parent :: Maybe Count }
  deriving (Generic, Written)

data LoopReading = LoopReading
  { at :: Time
  , untrusted :: [Text]
  , readers :: [Text]
  , rows :: [LoopRow]
  } deriving (Generic, Written)

-- | No value is a node that does not link.
data LoopRow = LoopRow
  { store :: Text
  , todo :: Text
  , value :: Maybe Worth
  , unlinked :: [Text]
  , path :: Maybe [LoopStep]
  } deriving (Generic, Written)

loops :: Literal -> Check
loops = rows @Loops "loops.py" \file -> concatMap loopCase file.cases

loopCase :: LoopCase -> Check
loopCase c = concat
  [ check (T.take 40 c.name) (traverse logOf readers) \logs ->
      let stores = together (Moment reading.at (reference reading.untrusted)) logs
       in concatMap (loopRow stores reading.at) reading.rows
  | reading <- c.readings
  , let readers = [held M.! label | label <- reading.readers] ]
  where
    held = M.fromList [(store.label, store) | store <- c.stores]
    logOf store = (store,) <$> readLog todos (chained store.events)
    loopRow stores at row = loopReading (at' (T.take 40 c.name <> " " <> row.todo) at) row home
      (valueAt stores (home, row.todo) at)
      where home = (held M.! row.store).genesis

loopReading :: Text -> LoopRow -> Home -> Reading -> Check
loopReading place row home reading =
  concat [near place want v | (Just (Worth want), Reads v _) <- [(row.value, reading)]]
    ++ expect place (isJust row.value, row.unlinked, row.path) case reading of
         Reads _ path -> (True, [], map (stepOf home) <$> path)
         Unlinked why -> (False, map (nodeName home) why.nodes, Nothing)

-- | The stores that a reader holds, each under its own genesis.
together :: Moment -> [(LoopStore, Todos)] -> Stores
together moment logs = Stores
  (M.fromList [(store.genesis, p) | (store, l) <- logs, p <- M.elems (alone l).prodromes])
  (M.fromList [(name, g) | (store, _) <- logs, Just name <- [store.name], Just g <- [store.genesis]])
  where alone l = storesOf limitByDefault M.empty M.empty l moment

-- | The legacy objects of some events, each on the one that it names.
chained :: [LoopEvent] -> Dag
chained events = M.fromList placed
  where
    placed = [ (nameOf o, o) | LoopEvent (Print e) parent <- events
             , let o = Is (Sealed (Previous (named <$> parent)) e) ]
    named (Count i) = fst (placed !! fromInteger i)

-- * Stores with definitions (§7.5)

-- | An append of a writer.
data Wrote = Wrote { writer :: Count, event :: Said } deriving (Generic, Written)

-- | A store holds todos and definitions.
data Said = Todo Event | Definition Defined

instance Written Said where
  form = Form out \place x ->
    (todo <$> readAt form place x) `orElse` (definition <$> readAt form place x)
    where
      out = \case
        Todo e -> write form (Print e)
        Definition d -> write form (Print d)
      todo (Print e) = Todo e
      definition (Print d) = Definition d
      orElse a b = either (const b) Right a

appends :: [Wrote] -> Writer ()
appends = traverse_ \w -> case w.event of
  Todo e -> append todos (nameOf root) e
  Definition d -> append definitions (nameOf root) d

-- | The stores of some writers, each with its own appends to one genesis.
replicas :: [Wrote] -> Either Why Dag
replicas events = M.unions <$> traverse alone (nub (map (.writer) events))
  where alone who = wrote (M.singleton (nameOf root) root) (appends [w | w <- events, w.writer == who])

root :: Object
root = Is (Genesis "a store" (Hex (T.replicate 32 "0")))

data Priced = Priced { todo :: Text, at :: Time, value :: Maybe Double, finding :: Maybe Text }
  deriving (Generic, Written)

priced :: Policy -> Dag -> Priced -> Check
priced who dag p =
  case [e.value | e <- entries limitByDefault M.empty dag (Moment p.at who), snd e.node == p.todo] of
    [Reads v _] -> near place p.value v ++ expect place p.finding Nothing
    [Unlinked why] -> expect place (p.value, p.finding) (Nothing, says <$> listToMaybe why.calls)
    readings -> expect place 1 (length readings)
  where place = at' p.todo p.at

data Defines = Defines { untrusted :: [Text], cases :: [DefineCase], unread :: [Unread] }
  deriving (Generic, Written)

data DefineCase = DefineCase { why :: Text, events :: [Wrote], reads :: [Priced], names :: [Named] }
  deriving (Generic, Written)

-- | The bodies of a name: those that a reader confirms, and those that someone claims.
data Named = Named { name :: Text, confirmed :: [Name], claimed :: [Name] }
  deriving (Eq, Show, Generic, Written)

-- | A text that is no definition.
data Unread = Unread { why :: Text, event :: Text } deriving (Generic, Written)

defines :: Literal -> Check
defines = rows @Defines "define.py" \file ->
  concatMap (defineCase (reference file.untrusted)) file.cases
    ++ concat [holds (T.take 60 why) (isLeft (parsed definitions.events text)) | Unread why text <- file.unread]

defineCase :: Policy -> DefineCase -> Check
defineCase who c = check (T.take 60 c.why) (replicas c.events) \dag ->
  let defined = sideOf definitions dag
      bodies policy x = sort (map bodyHash (bodiesIn defined policy (nameOf root, x)))
   in concatMap (priced who dag) c.reads
        ++ expect "the names" c.names [Named x (bodies who x) (bodies everything x) | (_, x) <- M.keys defined.streams]

-- * Snapshots of a term (§7.2)

newtype Snapshots = Snapshots { cases :: [SnapshotCase] }
  deriving (Generic)
  deriving anyclass (Written)

data SnapshotCase = SnapshotCase
  { why :: Text
  , events :: [Wrote]
  , source :: Text
  , at :: Time
  , term :: Print Closed
  , samples :: [Sample]
  , written :: Text
  , later :: [Wrote]
  , reads :: [Priced]
  } deriving (Generic, Written)

snapshots :: Literal -> Check
snapshots = rows @Snapshots "snapshot.py" \file -> concatMap snapshotCase file.cases

-- | The first writer holds the source of the snapshot, and the second one
-- writes the snapshot in a store of its own.
snapshotCase :: SnapshotCase -> Check
snapshotCase SnapshotCase { why, events, source, at, term = Print t, samples = given, written, later, reads } =
  check place ((,) <$> storeOf 0 <*> storeOf 1) \(claims, items) ->
    check place (taken claims) \snap -> concat
      [ expect place (printed form t) (printed form snap)
      , samples place given (meaning nothingBound snap)
      , check place (wrote items (priceAs snap *> appends [w | w <- later, w.writer == 1]))
          \dag -> concatMap (priced everything dag) reads
      ]
  where
    place = T.take 60 why
    storeOf writer = replicas [w | w <- events, w.writer == writer]
    priceAs snap = append todos (nameOf root) (about written at "ada" (SpecRevised (asTerm snap)))
    taken dag = first (show &. T.pack) ((.taken) <$> Link.snapshot stores (Just (nameOf root), source))
      where stores = storesOf limitByDefault M.empty dag (sideOf todos dag) (Moment at everything)
