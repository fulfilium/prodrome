{-# LANGUAGE NoFieldSelectors #-}
-- | @husk.py@: how a keeper reads the bytes under a name (SPEC §3).
module Husks (husks) where

import Data.Text (Text)
import GHC.Generics (Generic)

import Fold (Schema (events))
import Form
import Husk hiding (husks)
import Literal
import Object (Name)
import Todo (todos)
import Vector

newtype Husks = Husks { cases :: [HuskCase] } deriving (Generic) deriving anyclass (Written)

-- | The bytes under a name, and the answer of each of two readers.
data HuskCase = HuskCase { why :: Text, name :: Name, print :: Text, letter, todo :: Text }
  deriving (Generic, Written)

husks :: Literal -> Check
husks = rows @Husks "husk.py" \file -> concatMap huskCase file.cases

huskCase :: HuskCase -> Check
huskCase c = expect (c.why <> ": letter") c.letter (answer (kept (form @(Letter Sealed)) (Just emptied) c.name c.print))
  ++ expect (c.why <> ": todo") c.todo (answer (kept todos.events none c.name c.print))
  where
    emptied = Husking (form @(Letter Emptied)) "Dropped"
    none = Nothing :: Maybe (Husking ())

answer :: Kept whole husk -> Text
answer = \case
  Whole {} -> "whole"
  Husk {} -> "husk"
  Tampered -> "tampered"
  Unparsed {} -> "unparsed"

-- | The letter schema of the file. A letter as it was written holds sealed
-- parts, and its husk holds emptied ones: the shape is the same.
data Letter part
  = Wrote { _letter :: Text, _at :: Time, _actor :: Text, _body :: [part] }
  | Titled { _letter :: Text, _at :: Time, _actor :: Text, _title :: Text }
  deriving Generic

instance Written part => Written (Letter part)

data Sealed = Boxed { _key, _box :: Text } | Clear { _text :: Text } deriving (Generic, Written)
data Emptied = Dropped { _key :: Text } | Clear' { _text :: Text } deriving (Generic, Written)
