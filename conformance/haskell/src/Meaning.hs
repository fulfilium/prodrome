-- | SPEC §7: what a term means. A term is a function of time to a number in
-- [0, 1] or to no value, given the environment that it reads.
--
-- Numbers are exact, and an instant is a whole number of microseconds. A power
-- mean and an 'Importance' take a root or a power, which no fraction holds:
-- 'power' is the one place where a value goes through a floating number.
module Meaning (Value, meaning, power, powerMean, powerMeanFrom, atLeast, offset, samples, equal, onAxis, axis, lastBy, cycleStart) where

import Data.Ratio ((%))

import Env
import Literal (Span, Time, fromCivil)
import Term

-- | 'Nothing' is ∅, no value. It is the identity of each composition.
type Value = Maybe Rational

-- | The meaning of a term. It is defined on closed terms, so a reference or a
-- call has no value here: 'Link.link' and 'Body.expand' replace them before.
meaning :: Env -> Term -> Time -> Value
meaning env = cata $ \case
  Absent -> const Nothing
  Flat x -> const (Just (toRational x))
  Decay s e ends lead starts -> \now -> Just $
    let begins = onAxis (ends - lead)
     in if maybe False (now <) starts then 1
        else if now < begins then 0.98
        else if now >= ends then toRational e
        else between (begins, toRational s) (ends, toRational e) now
  Curve ps -> \now -> curve [(pointAt q, toRational (pointValue q)) | q <- ps] now
  Conj [] _ -> const (Just 0.5)
  Conj ts p -> \now -> powerMean p [(1, t now) | t <- ts]
  Mean ms p -> \now -> powerMean p [(toRational w, t now) | Member w t <- ms]
  Least ts -> \now -> least [t now | t <- ts]
  Offset d t -> \now -> offset (toRational d) <$> t now
  OffsetBy d t -> \now -> maybe id offset (d now) <$> t now
  Gate g b -> \now -> maybe id (\x -> max (1 - x)) (g now) <$> b now
  Importance w t -> \now -> (`power` w) <$> t now
  Shift d t -> \now -> t (onAxis (now + d))
  Within width p t -> \now -> powerMean p [(1, t at) | at <- samples width now]
  Periodic period anchor t -> \now -> t (onAxis (anchor + now - cycleStart period anchor now))
  Piecewise h ps -> \now -> maybe h piece (lastBy from now ps) now
  Recur x anchor t pending -> \now -> case lastBy id now (tendings env x) of
    Nothing -> pending now
    Just s -> t (onAxis (now - (s - anchor)))
  After x anchor t pending _ -> \now -> least $ case bindings env x of
    [] -> [pending now]
    several -> [reading now b | b <- several]
    where reading now = \case
            Done at | at <= now -> t (onAxis (now - (at - anchor)))
            Dropped at | at <= now -> Just 1
            _ -> pending now
  Ref _ -> const Nothing
  RefIn _ _ -> const Nothing
  Call _ _ -> const Nothing
  Leaf _ -> const Nothing

curve :: [(Time, Rational)] -> Time -> Value
curve ps now = case span ((<= now) . fst) ps of
  ([], []) -> Nothing
  ([], (_, x) : _) -> Just x
  (before, []) -> Just (snd (last before))
  (before, next : _) -> Just (between (last before) next now)

-- | The line between two points, at an instant.
between :: (Time, Rational) -> (Time, Rational) -> Time -> Rational
between (t0, x0) (t1, x1) now = x0 + (x1 - x0) * fromInteger (now - t0) / fromInteger (t1 - t0)

offset :: Rational -> Rational -> Rational
offset d x = x * (1 - abs d) + max 0 d

least :: [Value] -> Value
least xs = case [x | Just x <- xs] of { [] -> Nothing; some -> Just (minimum some) }

-- | The weighted power mean of the members that have a value: the geometric
-- mean where the exponent is 0.
powerMean :: Double -> [(Rational, Value)] -> Value
powerMean = powerMeanFrom 0.001

-- | The power mean that reads each value as at least a floor.
powerMeanFrom :: Rational -> Double -> [(Rational, Value)] -> Value
powerMeanFrom low p members = case [(fromRational w, fromRational (max low x)) | (w, Just x) <- members] of
  [] -> Nothing
  some -> Just . toRational $
    if p == 0 then exp (sum [w * log x | (w, x) <- some] / total) else (sum [w * x ** p | (w, x) <- some] / total) ** (1 / p)
    where total = sum (map fst some) :: Double

-- | A mean reads each value as at least 0.001.
atLeast :: Rational -> Rational
atLeast = max 0.001

power :: Rational -> Double -> Rational
power x w = toRational (fromRational x ** w :: Double)

-- | The 65 instants that a window reads, its two ends among them.
samples :: Span -> Time -> [Time]
samples width now = [onAxis (now + k * equal 64 width) | k <- [0 .. 64]]

-- | One of @n@ equal parts of a span, to the nearest microsecond, a half to even.
equal :: Integer -> Span -> Span
equal n width = round (width % n)

-- | The start of the cycle in force. The remainder is never negative.
cycleStart :: Span -> Time -> Time -> Time
cycleStart period anchor now = now - (now - anchor) `mod` period

-- | The last of some rows, in the order of their instants, at or before an
-- instant.
lastBy :: (a -> Time) -> Time -> [a] -> Maybe a
lastBy instantOf now = foldl (\found x -> if instantOf x <= now then Just x else found) Nothing

-- * The time axis

-- | The first and the last instant.
axis :: (Time, Time)
axis = (fromCivil (-262143, 1, 1), fromCivil (262143, 1, 1) - 1)

-- | An instant that would lie outside the axis is the end that it passes.
onAxis :: Time -> Time
onAxis = max (fst axis) . min (snd axis)
