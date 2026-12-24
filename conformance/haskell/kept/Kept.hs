-- | A pure function through a table of its answers. A table is a set of pairs of
-- a name and a result. A program can drop any pair at any time: the function
-- computes it again.
--
-- The name must cover every input that the result depends on. Then the table
-- changes when the program does the work, and never what the answer is.
module Kept (Table, again, kept) where

import Data.Functor.Compose
import Data.Functor.Foldable (Base, Recursive, elgot, project)
import Data.Map.Strict (Map)
import qualified Data.Map.Strict as M

type Table name a = Map name a

-- | @fmap@ through a table: the answer to each question, by the question's name.
-- The answers are the table for the next time.
again :: Ord name => (s -> a) -> Table name a -> Map name s -> Table name a
again f table = M.mapWithKey (\name s -> M.findWithDefault (f s) name table)

-- | @cata@ through a table: the same algebra, and a name for each node. The
-- result comes with the table for the next time.
--
-- The scheme is @elgot@: its step gives a layer to fold, or a result at once,
-- and a node that the table holds is a result at once.
kept :: (Ord name, Recursive t, Foldable (Base t))
  => (t -> name) -> (Base t a -> a) -> Table name a -> t -> (a, Table name a)
kept name algebra table = fmap (<> table) . elgot store look
  where
    look t = maybe (Right (Compose (name t, project t))) (Left . (, M.empty)) (M.lookup (name t) table)
    store (Compose (n, layer)) = (a, M.insert n a (foldMap snd layer))
      where a = algebra (fst <$> layer)
