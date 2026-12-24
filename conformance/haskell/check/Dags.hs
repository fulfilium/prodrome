{-# LANGUAGE NoFieldSelectors #-}
-- | @dag.py@: the graph of generated stores in the legacy envelopes.
module Dags (dags, Dags (..), DagCase (..), Stored (..), dagOf, filesOf, later) where

import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import GHC.Generics (Generic)

import Dag
import Env
import Fold
import Form
import Hex
import Literal
import Object
import Standing
import Todo
import Vector
import Verify (Entry (Bytes), Files, says, verify)

newtype Dags = Dags { dags :: [DagCase] } deriving (Generic) deriving anyclass (Written)

data DagCase = DagCase
  { seed :: Count
  , objects :: [Stored]
  , tips :: [Name]
  , linearisation :: [Name]
  , parents :: [Parents]
  , verify :: [Text]
  , env :: [State]
  , conflicts :: [Conflict]
  } deriving (Generic, Written)

-- | An object of a store, which the file calls @Object@.
data Stored = Object { name :: Name, literal :: Print Object } deriving (Generic, Written)

data Parents = Parents { name :: Name, parents :: [Name] } deriving (Eq, Show, Generic, Written)

data Conflict = Conflict { todo :: Text, kind :: Text, writes :: [Name] }
  deriving (Eq, Show, Generic, Written)

dags :: Literal -> Check
dags = rows @Dags "dag.py" \file -> concatMap dagCase file.dags

dagCase :: DagCase -> Check
dagCase c = check (printed form c.seed) (readLog todos dag) \l -> concat
  [ expect "names" (map (.name) c.objects) [nameOf o | Object _ (Print o) <- c.objects]
  , expect "tips" c.tips (tipsOf dag)
  , expect "linearisation" (Right c.linearisation) (linear dag)
  , expect "parents" c.parents [Parents name (parentsOf o) | (name, o) <- M.toAscList dag]
  , expect "env" (map stands c.env)
      [(x, b) | (g, x) <- M.keys l.streams, b <- (environment l moment g).bindings x]
  , expect "conflicts" c.conflicts
      [ Conflict x (T.toLower (T.pack (show register))) writes
      | (g, x) <- M.keys l.streams, (register, writes) <- conflicts l moment (g, x) ]
  , expect "verify" (map Just c.verify) (map (.says) (verify todos policy (filesOf dag)))
  ]
  where
    dag = dagOf c.objects
    policy = reference ["triage"]
    moment = Moment later policy

dagOf :: [Stored] -> Dag
dagOf objects = M.fromList [(name, o) | Object name (Print o) <- objects]

-- | A store that holds these objects, and nothing else.
filesOf :: Dag -> Files
filesOf dag = M.fromList
  [("objects/" <> digits name <> ".py", Bytes (encodeUtf8 (printed object o))) | (name, o) <- M.toList dag]

-- | An instant after every write of the vectors.
later :: Time
later = fromCivil (9999, 1, 1)
