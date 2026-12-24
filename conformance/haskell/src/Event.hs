{-# LANGUAGE NoFieldSelectors #-}
-- | SPEC §4: the events of the todo schema, with the reference payload.
--
-- An event is about a todo, and its payload is one of the shapes below. A
-- payload is a functor of the term that it holds. The declaration of each
-- shape is its literal form, field by field.
module Event
  ( About (..), Event, Payloads, event, about
  , Created (..), Completed (..), Cancelled (..), Reopened (..), Tended (..)
  , SpecRevised (..), EffectsRevised (..), EntryRevised (..), Authored (..)
  , Effects (..), Move (..), Bound (..), Outcome (..), Portion (..), Level (..)
  , EntryKind (..), EntryState (..), Source (..), SubTodo (..), Note (..), Site (..)
  , Prose (..), Identifier (..), Lines (..), EntryId (..)
  ) where

import Data.Coerce (coerce)
import Data.Map (Map)
import Data.String (IsString)
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Flow
import Form
import Literal
import Object (nameForm)
import Term (Term, cata, smart)
import Union

-- | What every event says beside its payload.
data About p = About { todo :: Text, at :: Time, actor :: Text, payload :: p, note :: Text }
  deriving (Eq, Ord)

type Payloads =
  '[ Created, Completed, Cancelled, Reopened, Tended
   , SpecRevised, EffectsRevised, EntryRevised, Authored ]

type Event = About (Union Payloads Term)

-- | The fields of a payload stand between those of its event, under its name.
instance Variants p => Variants (About p) where
  cases = About
    <$> field "todo" todoId (.todo)
    <*> field "at" instant (.at)
    <*> field "actor" actorName (.actor)
    <*> from (.payload) cases
    <*> fieldOr "" "note" text (.note)
instance Variants p => Written (About p)
instance Variants p => Show (About p) where show = T.unpack . printed form

-- | The form of an event, whose parser puts the term of it in normal form.
event :: Form Event
event = Form (write form) \place x -> normal <$> readAt form place x
  where
    normal :: Event -> Event
    normal e = e { payload = cata smart <$> e.payload }

-- | An event without a note.
about :: p :< Payloads => Text -> Time -> Text -> p Term -> Event
about todo at actor payload = About todo at actor (Is payload) ""

-- * The payloads

data Created a = Created { text :: Text }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Completed a = Completed
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Cancelled a = Cancelled
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Reopened a = Reopened
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Tended a = Tended
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data SpecRevised a = SpecRevised { spec :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data EffectsRevised a = EffectsRevised { effects :: Effects }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data EntryRevised a = EntryRevised
  { entry :: EntryId, kind :: EntryKind, words :: Prose, state :: EntryState }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Authored a = Authored
  { kind :: Identifier
  , created :: Time
  , body :: Prose
  , spec :: OrNone a
  , rationale :: OrEmpty [Text]
  , category :: OrBlank Identifier
  , waitingOn :: OrEmpty Text
  , detail :: OrEmpty Text
  , source :: Maybe Source
  , subtodos :: OrEmpty [SubTodo]
  , notes :: OrEmpty [Note]
  }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

-- * What doing a todo does to other todos, its situations

data Effects
  = Open { moves :: Map Text Move }
  | Due { deadline :: Time, moves' :: Map Text Outcome }
  deriving (Eq, Ord, Generic)
instance Written Effects

data Move = Move { bound :: Bound, likelihood :: Portion }
  deriving (Eq, Ord, Generic)
instance Written Move

data Bound
  = Closes { share :: Portion }
  | AtLeast { level :: Level }
  | AtMost { level :: Level }
  deriving (Eq, Ord, Generic)
instance Written Bound

data Outcome = Outcome { done :: Move, missed :: Level }
  deriving (Eq, Ord, Generic)
instance Written Outcome
instance Variants Outcome where
  cases = fromDeclaration `suchThat` \case
    Outcome (Move (AtLeast level) _) missed | missed > level ->
      Just "Outcome.missed must not be above the level of its AtLeast"
    _ -> Nothing

-- * What a record and an entry hold

data EntryKind = Note' | Decision | Rule
  deriving (Eq, Ord, Show, Enum, Bounded)
instance Written EntryKind where form = oneWord

data EntryState = InForce | Retired
  deriving (Eq, Ord, Show, Enum, Bounded)
instance Written EntryState where form = oneWord

data Source = Source
  { sender, subject :: Text, date :: Time, hash, threadId, messageId :: OrEmpty Text }
  deriving (Eq, Ord, Generic)
instance Written Source

data SubTodo = SubTodo { body :: Prose, done :: Bool }
  deriving (Eq, Ord, Generic)
instance Written SubTodo

data Note = Note { on :: Site, lines :: Lines }
  deriving (Eq, Ord, Generic)
instance Written Note

-- | The part of a record that a note is on.
data Site
  = Block | Tail | Todo | Created' | Category' | WaitingOn | Source' | Detail | Subtodos
  deriving (Eq, Ord, Show, Enum, Bounded)
instance Written Site where form = oneWord

-- * What a field holds

newtype Portion = Portion Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Portion where
  form = coerce (within 0 1 real & must "be in (0, 1], got 0" (> 0))

newtype Level = Level Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Level where form = coerce (within 0 1 real)

newtype EntryId = EntryId Text deriving newtype (Eq, Ord, Show, IsString)
instance Written EntryId where form = coerce nameForm

newtype Identifier = Identifier Text deriving newtype (Eq, Ord, Show, IsString)
instance Written Identifier where form = coerce identifier

newtype Lines = Lines [Text] deriving newtype (Eq, Ord, Show)
instance Written Lines where
  form = coerce (form @[Text] & must "not be empty" (not . null))

-- | A text that holds more than white space.
newtype Prose = Prose Text deriving newtype (Eq, Ord, Show, IsString)
instance Written Prose where
  -- White space is the Unicode property White_Space (SPEC §4).
  form = coerce (text & must "not be blank" (not . T.all (`elem` whiteSpace)))
    where whiteSpace = ['\x9' .. '\xD'] ++ ['\x20', '\x85', '\xA0', '\x1680'] ++ ['\x2000' .. '\x200A']
            ++ ['\x2028', '\x2029', '\x202F', '\x205F', '\x3000']
