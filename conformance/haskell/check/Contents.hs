{-# LANGUAGE NoFieldSelectors #-}
-- | @content.py@: the writes that the content conflict of a todo names.
module Contents (contents) where

import qualified Data.Map as M
import Data.Text (Text)
import GHC.Generics (Generic)

import Dags (Stored (..), dagOf, later)
import Fold
import Form
import Literal
import Object
import Standing
import Todo
import Vector

newtype Contents = Contents { cases :: [ContentCase] } deriving (Generic) deriving anyclass (Written)

data ContentCase = ContentCase
  { why :: Text
  , objects :: [Stored]
  , writes :: [Name]
  } deriving (Generic, Written)

contents :: Literal -> Check
contents = rows @Contents "content.py" \file -> concatMap contentCase file.cases

contentCase :: ContentCase -> Check
contentCase c = check c.why (readLog todos (dagOf c.objects)) \l -> concat
  [ expect "names" (map (.name) c.objects) [nameOf o | Object _ (Print o) <- c.objects]
  , expect "conflict" c.writes
      [ name | x <- M.keys l.streams, (Content, names) <- conflicts l moment x, name <- names ]
  ]
  where moment = Moment later (reference ["triage"])
