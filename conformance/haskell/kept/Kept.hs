-- | A pure function through a table of its answers. A table is a set of pairs of
-- a name and a result. A program can drop any pair at any time: the function
-- computes it again.
--
-- The name must cover every input that the result depends on. Then the table
-- changes when the program does the work, and never what the answer is.
module Kept (Table, remember, kept) where

import Control.Monad.Trans.State.Strict
import Data.Functor.Foldable (Base, Recursive, project)
import qualified Data.Map.Strict as M

import Flow

type Table k a = M.Map k a

-- | A function through a table. The body can use the same table.
remember :: Ord k => (s -> k) -> (s -> State (Table k a) a) -> s -> State (Table k a) a
remember name body s = gets (M.lookup (name s)) >>= \case
  Just a -> pure a
  Nothing -> do
    a <- body s
    modify' (M.insert (name s) a)
    pure a

-- | @cata@ through a table: the same algebra, and a name for each node.
kept :: (Ord k, Recursive t, Traversable (Base t)) => (t -> k) -> (Base t a -> a) -> t -> State (Table k a) a
kept name algebra = go
  where go = remember name (project &. traverse go &.> algebra)
