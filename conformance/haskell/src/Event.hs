-- | SPEC §4: the events of the todo schema, with the reference payload.
module Event
  ( Event (..), event, Effects (..), effects, Move (..), Bound (..), Outcome (..)
  , EntryKind (..), EntryState (..), entryKind, Source (..), SubTodo (..), Note (..)
  ) where

import Data.List (nub, sort)
import Data.Text (Text)
import qualified Data.Text as T

import Form
import Literal
import Object (Name, nameForm)
import Term (Term, term)

data Event
  = Created { todo :: Text, at :: Time, actor, title, note :: Text }
  | Completed { todo :: Text, at :: Time, actor, note :: Text }
  | Cancelled { todo :: Text, at :: Time, actor, note :: Text }
  | Reopened { todo :: Text, at :: Time, actor, note :: Text }
  | Tended { todo :: Text, at :: Time, actor, note :: Text }
  | SpecRevised { todo :: Text, at :: Time, actor :: Text, spec :: Term, note :: Text }
  | EffectsRevised { todo :: Text, at :: Time, actor :: Text, moved :: Effects, note :: Text }
  | EntryRevised { todo :: Text, at :: Time, actor :: Text, entry :: Name, sort_ :: EntryKind, saying :: Text, state :: EntryState, note :: Text }
  | Authored { todo :: Text, at :: Time, actor, kind :: Text, created :: Time, body :: Text, ownSpec :: Maybe Term
             , rationale :: [Text], category, waitingOn, detail :: Text, source :: Maybe Source
             , subtodos :: [SubTodo], notes :: [Note], note :: Text }
  deriving (Eq, Ord, Show)

-- | What doing a todo does to other todos, its situations.
data Effects = Open { gains :: [(Text, Move)] } | Due { deadline :: Time, outcomes :: [(Text, Outcome)] } deriving (Eq, Ord, Show)
data Move = Move { bound :: Bound, likelihood :: Double } deriving (Eq, Ord, Show)
data Bound = Closes Double | AtLeast Double | AtMost Double deriving (Eq, Ord, Show)
data Outcome = Outcome { done :: Move, missed :: Double } deriving (Eq, Ord, Show)

data EntryKind = ANote | ADecision | ARule deriving (Eq, Ord, Show)
data EntryState = InForce | Retired deriving (Eq, Ord, Show)

data Source = Source { sender, subject :: Text, date :: Time, hash, threadId, messageId :: Text } deriving (Eq, Ord, Show)
data SubTodo = SubTodo { item :: Text, isDone :: Bool } deriving (Eq, Ord, Show)
data Note = Note { on :: Literal, lines_ :: [Text] } deriving (Eq, Ord, Show)

event :: Form Event
event = variants
  [ ("Created", Created <$> field "todo" text todo <*> field "at" instant at <*> field "actor" text actor <*> field "text" text title <*> noted)
  , ("Completed", about Completed <*> noted)
  , ("Cancelled", about Cancelled <*> noted)
  , ("Reopened", about Reopened <*> noted)
  , ("Tended", about Tended <*> noted)
  , ("SpecRevised", about SpecRevised <*> field "spec" term spec <*> noted)
  , ("EffectsRevised", about EffectsRevised <*> field "effects" effects moved <*> noted)
  , ("EntryRevised", about EntryRevised <*> field "entry" nameForm entry <*> field "kind" entryKind sort_
      <*> field "words" (refine text (\s -> if T.null (T.strip s) then Just "must not be blank" else Nothing)) saying
      <*> field "state" (word [("in_force", InForce), ("retired", Retired)]) state <*> noted)
  , ("Authored", about Authored <*> field "kind" text kind <*> field "created" instant created <*> field "body" text body
      <*> field "spec" (orNone term) ownSpec <*> field "rationale" (tupleOf text) rationale <*> field "category" text category
      <*> field "waiting_on" text waitingOn <*> field "detail" text detail <*> field "source" (orNone sourced) source
      <*> field "subtodos" (tupleOf subtodo) subtodos <*> field "notes" (tupleOf noteOn) notes <*> noted)
  ]
  where about make = make <$> field "todo" text todo <*> field "at" instant at <*> field "actor" text actor
        noted = optionalField "" "note" text note

effects :: Form Effects
effects = variants
  [ ("Open", Open <$> field "moves" (bySituation move) gains)
  , ("Due", Due <$> field "deadline" instant deadline <*> field "moves" (bySituation outcome) outcomes)
  ]

-- | A map from situations: pairs, sorted by the situation, each once.
bySituation :: Form a -> Form [(Text, a)]
bySituation form = refine (tupleOf pair) $ \pairs ->
  if map fst pairs == sort (nub (map fst pairs)) then Nothing else Just "must be sorted by situation, with each situation once"
  where
    pair = Form (\(s, a) -> Tuple [Str s, write form a]) $ \place -> \case
      Tuple [Str s, x] -> (,) s <$> readAt form place x
      _ -> Left (place <> " must hold pairs of a situation and a move")

move :: Form Move
move = only "Move" (Move <$> field "bound" boundForm bound <*> field "likelihood" portion likelihood)

boundForm :: Form Bound
boundForm = variants
  [ ("Closes", Closes <$> field "share" portion amount)
  , ("AtLeast", AtLeast <$> field "level" (realIn 0 1) amount)
  , ("AtMost", AtMost <$> field "level" (realIn 0 1) amount)
  ]
  where amount = \case Closes x -> x; AtLeast x -> x; AtMost x -> x

portion :: Form Double
portion = refine (realIn 0 1) (\x -> if x > 0 then Nothing else Just "must be in (0, 1], got 0")

outcome :: Form Outcome
outcome = only "Outcome" $ Outcome <$> field "done" move done <*> field "missed" (realIn 0 1) missed `suchThat` \case
  Outcome (Move (AtLeast level) _) miss | miss > level -> Just "Outcome.missed must not be above the level of its AtLeast"
  _ -> Nothing

-- | A closed set of values, each written as a word.
word :: Eq a => [(Text, a)] -> Form a
word table = Form (\a -> Str (head [w | (w, a') <- table, a == a'])) $ \place x ->
  maybe (Left (place <> " must be one of " <> T.intercalate ", " (map fst table))) Right (lookup x [(Str w, a) | (w, a) <- table])

entryKind :: Form EntryKind
entryKind = word [("note", ANote), ("decision", ADecision), ("rule", ARule)]

sourced :: Form Source
sourced = only "Source" (Source <$> field "sender" text sender <*> field "subject" text subject <*> field "date" instant date
  <*> field "hash" text hash <*> field "thread_id" text threadId <*> field "message_id" text messageId)

subtodo :: Form SubTodo
subtodo = only "SubTodo" (SubTodo <$> field "body" text item <*> field "done" boolean isDone)

noteOn :: Form Note
noteOn = only "Note" (Note <$> field "on" (Form id (const Right)) on <*> field "lines" (tupleOf text) lines_)
