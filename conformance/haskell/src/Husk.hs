-- | SPEC §3: how a keeper of record reads the bytes that a store holds under a
-- name. A husk is a change whose sealed parts were dropped, under the name of
-- the whole change.
module Husk (Husking (..), Kept (..), kept) where

import Data.Text (Text)

import Form
import Literal
import Object

-- | How a schema writes a husk: the events with the dropped form of a part and
-- no sealed form, and the constructor of a dropped part.
data Husking husk = Husking { husks :: Form husk, dropped :: Text }

data Kept whole husk = Whole Object whole | Husk Object husk | Tampered | Unparsed Why
  deriving (Eq, Show)

-- | A schema without husks gives no 'Husking': there, bytes that do not hash to
-- the name are tampered.
kept :: Form whole -> Maybe (Husking husk) -> Name -> Text -> Kept whole husk
kept whole husking name source
  | sha256 source == name = either Unparsed id $ do
      o <- parsed object source
      Whole o <$> maybe (Left "the object holds no event") (readAt whole "") (eventOf o)
  | Just h <- husking
  , Right o@(Change _ _ e) <- parsed object source
  , printed object o == source
  , mentions (dropped h) e
  , Right e' <- readAt (husks h) "" e = Husk o e'
  | otherwise = Tampered
