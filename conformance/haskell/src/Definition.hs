-- | SPEC §4, "The schema of definitions", and §6, "The registers of a name": a
-- definition gives a name to a body.
module Definition (Defined (..), Named (..), definitions, bodiesIn, bodyHash, bodiesOf) where

import Data.Coerce (coerce)
import Data.List (nub)
import qualified Data.Map as M
import Data.Text (Text)
import GHC.Generics (Generic)

import Body
import Flow
import Fold
import Form
import Literal
import Hex
import Object (Actor (..), Name)
import Standing
import Term (hashOfLiteral)

data Defined = Defined { name :: Named, at :: Time, actor :: Actor, body :: Body, note :: Text }
  deriving (Eq, Ord, Show, Generic)
instance Written Defined

-- | A word never has the form of a hash, because a call names a body by its
-- hash.
newtype Named = Named { word :: Text } deriving newtype (Eq, Ord, Show)
instance Written Named where
  form = coerce (text & must "be a word" \w -> isIdentifier w && not (isHex 64 w))

-- | A word has one register, which is discrete.
definitions :: Schema Defined ()
definitions = Schema
  { events = form
  , entity = (.name.word)
  , stamped = \d -> (d.at, d.actor.who)
  , asks = const True
  , writing = const [()]
  , order = const discrete
  , called = const "definition"
  , cites = const []
  , saying = const Nothing
  }

-- | The bodies that a word reads: two or more are a conflict. A word is read at
-- no instant, so each write that the reader holds counts.
bodiesIn :: Log Defined () -> Policy -> Entity -> [Body]
bodiesIn l who x = nub (map (.body) (candidates l never x ()))
  where never = Moment (fromCivil (10000, 1, 1)) who

-- | The bodies of a prodrome: each that some 'Defined' gives, whoever wrote it
-- and whenever.
bodiesOf :: Log Defined () -> Name -> Bodies
bodiesOf l g = M.fromList
  [ (bodyHash d.body, d.body)
  | ((g', _), ds) <- M.toList l.streams, g' == g, (_, d) <- ds ]

-- | The name of a body, by which a call names it.
bodyHash :: Body -> Name
bodyHash = hashOfLiteral . write form
