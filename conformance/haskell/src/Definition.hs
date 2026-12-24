-- | SPEC §4, "The schema of definitions", and §6, "The registers of a name": a
-- definition gives a name to a body.
module Definition (Defined (..), definitions, bodiesIn, bodyHash, bodiesOf) where

import Data.Char (isAlpha, isAlphaNum, isAscii)
import Data.List (nub)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Body
import Fold
import Form
import Literal
import Object (Name, isHex)
import Standing
import Term (hashOfLiteral)

data Defined = Defined { name :: Text, at :: Time, actor :: Text, body :: Body, note :: Text }
  deriving (Eq, Ord, Show)

-- | A word has one register, which is discrete.
definitions :: Schema Defined ()
definitions = Schema
  { events = only "Defined" (Defined <$> field "name" word name <*> field "at" instant at <*> field "actor" actorName actor
      <*> field "body" bodyForm body <*> field "note" text note)
  , entity = name, stamped = \d -> (at d, actor d), asks = const True
  , writing = const [()], order = const discrete, called = const "definition", cites = const [] }

-- | A word never has the form of a hash, because a call names a body by its
-- hash.
word :: Form Text
word = refine text $ \w -> case T.uncons w of
  Just (c, rest) | isAscii c && isAlpha c && T.all (\x -> isAscii x && (isAlphaNum x || x == '_')) rest && not (isHex 64 w) -> Nothing
  _ -> Just "must be a word"

-- | The bodies that a word reads: two or more are a conflict. A word is read at
-- no instant, so each write that the reader holds counts.
bodiesIn :: Log Defined () -> Policy -> Entity -> [Body]
bodiesIn l who x = nub (map body (candidates l (Moment (fromCivil (10000, 1, 1)) who) x ()))

-- | The bodies of a prodrome: each that some 'Defined' gives, whoever wrote it
-- and whenever.
bodiesOf :: Log Defined () -> Name -> Bodies
bodiesOf l g = M.fromList [(bodyHash (body d), body d) | ((g', _), ds) <- M.toList (streams l), g' == g, (_, d) <- ds]

-- | The name of a body, by which a call names it.
bodyHash :: Body -> Name
bodyHash = hashOfLiteral . write bodyForm
