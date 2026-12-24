-- | The operators for an expression that reads from left to right: first the
-- value, then each step.
module Flow (module Flow, (&)) where

import Data.Function ((&))
import qualified Data.Set as S

-- | One step, then the next.
infixl 2 &.
(&.) :: (a -> b) -> (b -> c) -> a -> c
(&.) = flip (.)

-- | A step for each value inside.
infixl 1 &>
(&>) :: Functor f => f a -> (a -> b) -> f b
(&>) = flip (<$>)

-- | One step, then the next for each value inside.
infixl 3 &.>
(&.>) :: Functor f => (a -> f b) -> (b -> c) -> a -> f c
(f &.> g) x = g <$> f x

-- | The values of a list in ascending order, each once.
distinct :: Ord a => [a] -> [a]
distinct = S.fromList &. S.toAscList
