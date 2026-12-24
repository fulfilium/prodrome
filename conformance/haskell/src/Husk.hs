-- | SPEC §3: how a keeper of record reads the bytes that a store holds under a
-- name. A husk is a change whose sealed parts were dropped, under the name of
-- the whole change.
module Husk (Husking (..), Kept (..), kept) where

import Data.Text (Text)

import Flow
import Form
import Hex
import Literal
import Object
import Union

-- | How a schema writes a husk: the events with the dropped form of a part and
-- no sealed form, and the constructor of a dropped part.
data Husking husk = Husking { husks :: Form husk, dropped :: Text }

data Kept whole husk
  = Whole Object whole
  | Husk Object husk
  | Tampered
  | Unparsed Why
  deriving (Eq, Show)

-- | A schema without husks gives no 'Husking': there, bytes that do not hash to
-- the name are tampered.
kept :: Form whole -> Maybe (Husking husk) -> Name -> Text -> Kept whole husk
kept whole husking name source
  | sha256 source == name = either Unparsed id do
      o <- parsed object source
      e <- eventOf o & maybe (Left "the object holds no event") (readAt whole "")
      pure (Whole o e)
  | Just how <- husking
  , Right o@(Is (Change _ _ event)) <- parsed object source
  , printed object o == source
  , mentions how.dropped event
  , Right e <- readAt how.husks "" event = Husk o e
  | otherwise = Tampered
