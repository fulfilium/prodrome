-- | SPEC §7.1, the chain compiler: a term and what one environment says of it,
-- as a term that reads no environment.
--
-- @meaning nothingBound (compile env t) = meaning env t@ (law 13).
module Chain (compile, resolve, Note (..), Fate (..), notes, compileChain) where

import Data.Foldable (toList)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Text (Text)

import Env
import Literal
import Meaning (onAxis)
import Term

compile :: Env -> Term -> Term
compile env = normalize . resolve env

-- | The compiled term before its normal form.
resolve :: Env -> Term -> Term
resolve env = cata $ \case
  After x anchor t pending _ -> leastOf (case bindings env x of
    [] -> [pending]
    several -> [link anchor t pending b | b <- several])
  Recur x anchor t pending -> piecewise pending [Piece s (slid (anchor - s) t) | s <- tendings env x]
  Piecewise h ps -> piecewise h ps
  l -> Term l
  where
    link anchor t pending = \case
      StillOpen -> pending
      Done at -> piecewise pending [Piece at (slid (anchor - at) t)]
      Dropped at -> piecewise pending [Piece at (Term (if holdsAbsent t then Gate t (flat 1) else Offset 1 t))]
    slid 0 t = t
    slid d t = Term (Shift d t)
    holdsAbsent = cata (\case Absent -> True; l -> or l)

-- | What became of one link of a term.
data Note = Note { upstream :: Text, fate :: Fate } deriving (Eq, Ord, Show)

-- | A link that completed has its slippage, and the first instant at which its
-- own demand can be met.
data Fate = Pending | Completed { slippage :: Span, ready :: Maybe Time } | Moot { since :: Time }
  deriving (Eq, Ord, Show)

notes :: Env -> Term -> [Note]
notes env = cata $ \case
  l@(After x anchor _ _ needs') -> map (Note x . became anchor needs') (if null (bindings env x) then [StillOpen] else bindings env x) ++ concat l
  l -> concat l
  where
    became anchor needs' = \case
      StillOpen -> Pending
      Done at -> Completed (at - anchor) (onAxis . (at +) <$> needs')
      Dropped at -> Moot at

-- | Each function compiled, or the path of a loop of links between them.
compileChain :: Env -> Map Text Term -> Either [Text] (Map Text Term)
compileChain env functions = compile env <$> functions <$ mapM_ (walk []) (M.keys functions)
  where
    walk path x
      | x `elem` path = Left (reverse (x : takeWhile (/= x) path ++ [x]))
      | otherwise = mapM_ (walk (x : path)) (maybe [] links (M.lookup x functions))
    links = cata $ \case l@After { event = x } -> x : concat (toList l); l -> concat l
