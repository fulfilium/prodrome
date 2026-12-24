-- | SPEC §7: what a term means. A term is a function of time to a number in
-- [0, 1] or to no value, given the environment that it reads.
--
-- Numbers are exact, and an instant is a whole number of microseconds. A power
-- mean and an 'Importance' take a root or a power, which no fraction holds:
-- 'power' is the one place where a value goes through a floating number.
module Meaning
  ( Value, Means (..), Combines (..), Moves (..), meaning, pointwise, readUnder, sinceTended
  , power, powerMean, powerMeanFrom, atLeast, offset, samples, equal, onAxis, axis, cycleStart
  ) where

import Data.Foldable (toList)
import Data.List.NonEmpty (NonEmpty)
import qualified Data.List.NonEmpty as N
import Data.Maybe (catMaybes)
import Data.Ratio ((%))
import Data.SOP (All)

import Env
import Literal (Span, Time, fromCivil)
import Term
import Union (Union, over)

-- | 'Nothing' is ∅, no value. It is the identity of each composition.
type Value = Maybe Rational

-- | A shape means a function of time, given that of each of its children.
-- 'Ref', 'RefIn' and 'Call' have no instance, so an open term has no meaning.
class Functor f => Means f where
  means :: Env -> f (Time -> Value) -> Time -> Value

  -- | Whether the function is constant because those of the children are.
  still :: f Bool -> Bool
  still _ = False

meaning :: Env -> Closed -> Time -> Value
meaning env = cata (over @Means (means env))

-- * The shapes that combine values

-- | A shape that reads its children at the instant of the reading alone.
class Combines f where
  combine :: f Value -> Value

-- | 'means' is the pointwise lifting of 'combine' to functions of time.
newtype Pointwise f a = Pointwise (f a) deriving (Functor, Foldable)

instance (Functor f, Foldable f, Combines f) => Means (Pointwise f) where
  means _ (Pointwise shape) now = combine (($ now) <$> shape)
  still = and

deriving via Pointwise Absent instance Means Absent
deriving via Pointwise Flat instance Means Flat
deriving via Pointwise Conj instance Means Conj
deriving via Pointwise Mean instance Means Mean
deriving via Pointwise Least instance Means Least
deriving via Pointwise Offset instance Means Offset
deriving via Pointwise OffsetBy instance Means OffsetBy
deriving via Pointwise Gate instance Means Gate
deriving via Pointwise Importance instance Means Importance

instance Combines Absent where
  combine Absent = Nothing

instance Combines Flat where
  combine (Flat x) = Just (toRational x)

instance Combines Conj where
  combine (Conj [] _) = Just 0.5
  combine (Conj xs (Sharpness p)) = powerMean p [(1, x) | x <- xs]

instance Combines Mean where
  combine (Mean xs p) = powerMean p [(toRational w, x) | Member w x <- toList xs]

instance Combines Least where
  combine (Least xs) = least xs

instance Combines Offset where
  combine (Offset d x) = offset (toRational d) <$> x

instance Combines OffsetBy where
  combine (OffsetBy d x) = maybe id offset d <$> x

instance Combines Gate where
  combine (Gate g x) = maybe id (max . (1 -)) g <$> x

instance Combines Importance where
  combine (Importance (Weight w) x) = (`power` w) <$> x

-- * The shapes that read one child at another instant

-- | A shape that chooses a child and the instant at which it reads it. It
-- cannot look at what the child gives, because that has any type:
-- @g . move env shape = move env (fmap (g .) shape)@.
class Moves f where
  move :: Env -> f (Time -> a) -> Time -> a

newtype Moving f a = Moving (f a) deriving Functor

instance (Functor f, Moves f) => Means (Moving f) where
  means env (Moving shape) = move env shape

deriving via Moving Shift instance Means Shift
deriving via Moving Periodic instance Means Periodic
deriving via Moving Piecewise instance Means Piecewise
deriving via Moving Recur instance Means Recur

instance Moves Shift where
  move _ (Shift (Reach d) t) now = t (onAxis (now + d))

instance Moves Periodic where
  move _ (Periodic period anchor t) now = t (onAxis (anchor + now - cycleStart period anchor now))

instance Moves Piecewise where
  move _ (Piecewise h ps) now = maybe h (.term) (lastBy (.at) now (toList ps)) now

instance Moves Recur where
  move env shape@(Recur _ _ t pending) now = maybe (pending now) t (sinceTended env shape now)

-- | The instant at which a 'Recur' reads its term, if its todo was tended.
sinceTended :: Env -> Recur a -> Time -> Maybe Time
sinceTended env (Recur (TodoId x) anchor _ _) now =
  (\s -> onAxis (now - (s - anchor))) <$> lastBy id now (tendings env x)

-- * The shapes that read the clock

instance Means Decay where
  means _ (Decay s e end (LeadUp (Length lead)) start) now
    | maybe False (now <) start = Just 1
    | now < begin = Just 0.98
    | now >= end = Just (toRational e)
    | otherwise = Just (between (begin, toRational s) (end, toRational e) now)
    where begin = onAxis (end - lead)

instance Means Curve where
  means _ (Curve (Rising points)) now = Just case N.span ((<= now) . fst) line of
    ([], (_, x) : _) -> x
    (before, next : _) -> between (last before) next now
    (_, []) -> snd (N.last line)
    where line = (\q -> (q.at, toRational q.value)) <$> points

instance Means Within where
  means _ (Within width (Power p) t) now = powerMeanFrom 0.001 p [(1, t at) | at <- samples width now]

instance Means After where
  means env shape@(After (EventName x) _ _ _ _) now = case bindings env x of
    [] -> readUnder shape now StillOpen
    b : bs -> least (readUnder shape now <$> b N.:| bs)

-- | What an 'After' reads under one binding of its event.
readUnder :: After (Time -> Value) -> Time -> Binding -> Value
readUnder (After _ anchor t pending _) now = \case
  Done at | at <= now -> t (onAxis (now - (at - anchor)))
          | otherwise -> pending now
  Dropped at | at <= now -> Just 1
             | otherwise -> pending now
  StillOpen -> pending now

-- * What stands still

-- | Whether a layer has the same value at each instant where its children do.
pointwise :: All Means fs => Union fs a -> Bool
pointwise = over @Means (still . (True <$))

-- * The arithmetic

least :: NonEmpty Value -> Value
least xs = case catMaybes (toList xs) of { [] -> Nothing; some -> Just (minimum some) }

-- | The line between two points, at an instant.
between :: (Time, Rational) -> (Time, Rational) -> Time -> Rational
between (t0, x0) (t1, x1) now = x0 + (x1 - x0) * fromInteger (now - t0) / fromInteger (t1 - t0)

offset :: Rational -> Rational -> Rational
offset d x = x * (1 - abs d) + max 0 d

-- | The weighted power mean of the members that have a value: the geometric
-- mean where the exponent is 0.
powerMean :: Exponent -> [(Rational, Value)] -> Value
powerMean (Exponent p) = powerMeanFrom 0.001 p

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
samples :: Length -> Time -> [Time]
samples (Length width) now = [onAxis (now + k * equal 64 width) | k <- [0 .. 64]]

-- | One of @n@ equal parts of a span, to the nearest microsecond, a half to even.
equal :: Integer -> Span -> Span
equal n width = round (width % n)

-- | The start of the cycle in force. The remainder is never negative.
cycleStart :: Length -> Time -> Time -> Time
cycleStart (Length period) anchor now = now - (now - anchor) `mod` period

-- * The time axis

-- | The first and the last instant.
axis :: (Time, Time)
axis = (fromCivil (-262143, 1, 1), fromCivil (262143, 1, 1) - 1)

-- | An instant that would lie outside the axis is the end that it passes.
onAxis :: Time -> Time
onAxis = max (fst axis) . min (snd axis)
