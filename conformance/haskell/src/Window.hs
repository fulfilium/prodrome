-- | SPEC §7, "Within": the number that the 65 samples of a window stand for.
--
-- The SPEC defines @Within@ by its samples. The limit of more and more samples
-- is the power mean over the whole window, an integral, and for a term that is
-- a line between its breakpoints that integral has a closed form.
module Window (whole, windows) where

import qualified Data.Set as S

import Env (nothingBound)
import Literal (Time)
import Meaning
import Series
import Term

-- | The power mean of a term of the exact fragment over a window.
whole :: Length -> Double -> Closed -> Time -> Value
whole (Length width) p t now
  | width == 0 = f now
  | null pieces = Nothing
  | otherwise = Just (toRational (from' (sum [w * m | (w, m) <- pieces] / sum (map fst pieces))))
  where
    f = meaning nothingBound t
    (start, end) = (onAxis (min now (now + width)), onAxis (max now (now + width)))
    edges = S.toAscList (S.fromList (start : end : [i | b <- breaks t, let i = instant b, start < i, i < end]))
    pieces = [ (fromInteger (b - a), lineMean (fromRational x) (fromRational y))
             | (a, b) <- zip edges (drop 1 edges), Just x <- [f a], Just y <- [f (b - 1)] ]
    from' m = if p == 0 then exp m else m ** (1 / p)

    -- The mean of the p-th power along a line, with each value at least 0.001.
    lineMean x y
      | min x y < low && low < max x y = let part = (max x y - low) / abs (x - y) in part * lineMean low (max x y) + (1 - part) * power' low
      | otherwise = smooth (max low x) (max low y)
    low = 0.001 :: Double
    power' u = if p == 0 then log u else u ** p
    smooth x y
      | abs (y - x) < 1e-5 = power' ((x + y) / 2)
      | otherwise = (integral y - integral x) / (y - x)
    integral u
      | p == 0 = u * log u - u
      | p == -1 = log u
      | otherwise = u ** (p + 1) / (p + 1)

-- | Each window of a term whose inside is exact, at any depth.
windows :: Closed -> [(Length, Double, Closed)]
windows t = [(w, p, inner) | Term (Within w (Power p) inner) <- [t], exact inner]
  ++ concatMap windows (children t)
