-- | SPEC §7.1, the chain compiler: a term and what one environment says of it,
-- as a term that reads no environment.
--
-- @meaning nothingBound (compile env t) = meaning env t@ (law 13).
module Chain (compile, resolve, normalize, Note (..), Fate (..), notes, compileChain) where

import Data.Foldable (toList)
import Data.List (nub, sort)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Text (Text)

import Env
import Literal
import Meaning (onAxis, pointwise)
import Term

compile :: Env -> Closed -> Closed
compile env = normalize . resolve env

-- | The compiled term before its normal form.
resolve :: Env -> Closed -> Closed
resolve env = cata \case
  Is (After (EventName x) anchor t pending _) -> leastOf case bindings env x of
    [] -> [pending]
    several -> link anchor t pending <$> several
  Is (Recur (TodoId x) anchor t pending) ->
    piecewise pending [Piece s (slid (anchor - s) t) | s <- tendings env x]
  l -> smart l
  where
    link anchor t pending = \case
      StillOpen -> pending
      Done at -> piecewise pending [Piece at (slid (anchor - at) t)]
      Dropped at ->
        piecewise pending [Piece at (if holdsAbsent t then Term (Gate t (flat 1)) else Term (Offset 1 t))]
    slid 0 t = t
    slid d t = Term (Shift (Reach d) t)
    holdsAbsent = cata \case { Is Absent -> True; l -> or l }

-- | Push each pointwise layer under the schedules of its children, and move
-- the instants of a schedule under a 'Shift'. The meaning stays.
normalize :: Closed -> Closed
normalize = cata \case
  Is (Shift d@(Reach span) t) | Term (Piecewise h ps) <- t ->
    piecewise (Term (Shift d h)) [Piece (at - span) (Term (Shift d u)) | Piece at u <- toList ps]
  l | pointwise l, instants@(_ : _) <- nub (sort (foldMap knots l)) ->
        piecewise (Tree (headOf <$> l)) [Piece at (Tree (inForce at <$> l)) | at <- instants]
    | otherwise -> smart l
  where
    knots = \case { Term (Piecewise _ ps) -> (.at) <$> toList ps; _ -> [] }
    headOf = \case { Term (Piecewise h _) -> h; t -> t }
    inForce at = \case
      Term (Piecewise h ps) -> maybe h (.term) (lastBy (.at) at (toList ps))
      t -> t

-- | What became of one link of a term.
data Note = Note { upstream :: Text, fate :: Fate } deriving (Eq, Ord, Show)

-- | A link that completed has its slippage, and the first instant at which its
-- own demand can be met.
data Fate = Pending | Completed { slippage :: Span, ready :: Maybe Time } | Moot { since :: Time }
  deriving (Eq, Ord, Show)

notes :: Env -> Closed -> [Note]
notes env = cata \case
  l@(Is (After (EventName x) anchor _ _ needs')) -> (Note x . became anchor needs' <$> known x) ++ concat l
  l -> concat l
  where
    known x = case bindings env x of { [] -> [StillOpen]; several -> several }
    became anchor needs' = \case
      StillOpen -> Pending
      Done at -> Completed (at - anchor) ((\(Length need) -> onAxis (at + need)) <$> needs')
      Dropped at -> Moot at

-- | Each function compiled, or the path of a loop of links between them.
compileChain :: Env -> Map Text Closed -> Either [Text] (Map Text Closed)
compileChain env functions = compile env <$> functions <$ mapM_ (walk []) (M.keys functions)
  where
    walk path x
      | x `elem` path = Left (reverse (x : takeWhile (/= x) path ++ [x]))
      | otherwise = mapM_ (walk (x : path)) (maybe [] links (M.lookup x functions))
    links = cata \case { l@(Is (After (EventName x) _ _ _ _)) -> x : concat l; l -> concat l }
