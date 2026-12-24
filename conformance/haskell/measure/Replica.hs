-- | A replica that is asked for the list of its todos again and again. It keeps
-- the objects that it has parsed, and the tables of the last reading ("Again").
module Replica (Replica, empty, asked) where

import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Again
import Answers (held, row)
import Dag (history)
import Form (instant, parsed)
import Literal
import Object (Name, Object)

data Replica = Replica { objects :: M.Map Name Object, tables :: Tables }

empty :: Replica
empty = Replica M.empty noTables

-- | The list at an instant once the replica holds some more prints, one on each
-- line, and the replica for the next question.
asked :: Text -> Text -> Replica -> Either Why (Text, Replica)
asked at prints replica = do
  now <- parsed instant at
  more <- held prints
  let objects' = M.union more replica.objects
      (rows, tables') = list now (history objects') replica.tables
  pure (T.unlines (map (uncurry row) rows), Replica objects' tables')
