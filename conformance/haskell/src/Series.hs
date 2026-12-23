-- | SPEC §7: the breakpoints of a term, its series, and the next change of
-- what a view shows.
module Series
  ( Break (..), instant, Trace (..), Traces (..), traced, exact, breaks, series
  , Rounding (..), Observation (..), observe, NextChange (..), nextChange
  ) where

import Data.Foldable (toList)
import Data.Functor.Foldable (zygo)
import Data.List (tails)
import qualified Data.Set as Set

import Chain (normalize)
import Env (nothingBound)
import Literal (Time, second)
import Meaning
import Term
import Union (over)

-- | Where the line of a term bends, and where its value jumps.
data Break = Bend Time | Jump Time
  deriving (Eq, Ord, Show)

instant :: Break -> Time
instant = \case { Bend t -> t; Jump t -> t }

-- | What a term is as a curve.
data Trace
  = Constant         -- ^ A composite of constants.
  | Lines [Break]    -- ^ The exact fragment: a line between two breakpoints.
  | Sampled [Break]  -- ^ Any other term, with the breakpoints of its exact parts.
  deriving (Eq, Show)

-- | The breakpoints of several curves together.
instance Semigroup Trace where
  Constant <> t = t
  t <> Constant = t
  Lines bs <> Lines cs = Lines (bs <> cs)
  t <> u = Sampled (knots t <> knots u)

instance Monoid Trace where
  mempty = Constant

knots :: Trace -> [Break]
knots = \case { Constant -> []; Lines bs -> bs; Sampled bs -> bs }

-- | The trace of the normal form of a term.
traced :: Closed -> Trace
traced = zygo meant (over @Traces trace) . normalize
  where meant = over @Means (means nothingBound)

exact :: Closed -> Bool
exact t = case traced t of { Sampled _ -> False; _ -> True }

breaks :: Closed -> [Break]
breaks = knots . traced

-- | A shape has a trace, given the meaning and the trace of each child. By
-- default a shape of constants is constant, and any other shape is sampled.
class Means f => Traces f where
  trace :: f (Time -> Value, Trace) -> Trace
  trace shape
    | still ((== Constant) . snd <$> shape) = Constant
    | otherwise = Sampled []

instance Traces Absent
instance Traces Flat
instance Traces Conj
instance Traces Mean
instance Traces Gate
instance Traces Importance
instance Traces Within
instance Traces Periodic
instance Traces After
instance Traces Recur

instance Traces Decay where
  trace (Decay _ _ end (LeadUp (Length lead)) start) =
    Lines (Jump (onAxis (end - lead)) : Bend end : map Jump (toList start))

instance Traces Curve where
  trace (Curve points) = Lines (Bend . (.at) <$> toList points)

instance Traces Offset where
  trace (Offset _ (_, t)) = inside t

instance Traces OffsetBy where
  trace (OffsetBy (_, d) (_, t)) = case (d, t) of
    (Constant, _) -> inside t
    (_, Constant) -> inside d
    _ -> Sampled []

instance Traces Shift where
  trace (Shift (Reach d) (_, t)) = case t of
    Sampled _ -> Sampled []
    _ -> Lines (moved <$> knots t)
    where moved = \case { Bend i -> Bend (onAxis (i - d)); Jump i -> Jump (onAxis (i - d)) }

-- | A schedule has the breakpoints of each piece, in force or not.
instance Traces Piecewise where
  trace shape@(Piecewise _ ps) = Lines (Jump . (.at) <$> toList ps) <> foldMap snd shape

instance Traces Least where
  trace (Least members) = case foldMap snd members of
    Lines own -> Lines (own <> crossings (fst <$> toList members) (instant <$> own))
    t -> inside t

-- | The trace of a line in the value of a child. Only a schedule shows the
-- breakpoints of its exact parts where it is sampled.
inside :: Trace -> Trace
inside = \case { Sampled _ -> Sampled []; t -> t }

-- | The whole microsecond nearest to each instant where the lines of two
-- members cross, inside each stretch between two breakpoints.
crossings :: [Time -> Value] -> [Time] -> [Break]
crossings members own =
  [ Bend (a + floor (x + 1 / 2))
  | (a, b) <- zip edges (drop 1 edges), b - a > 1
  , f : others <- tails members, g <- others
  , Just d0 <- [(-) <$> f a <*> g a], Just d1 <- [(-) <$> f (b - 1) <*> g (b - 1)], d0 /= d1
  , let x = d0 * fromInteger (b - 1 - a) / (d0 - d1), x > 0, x < fromInteger (b - a) ]
  where edges = Set.toAscList (Set.fromList (fst axis : snd axis : own))

-- | The knots over a window: its two ends, each breakpoint inside, and the
-- second before each jump. A term that is not exact has 97 equally spaced
-- samples besides.
series :: (Time -> Value) -> Closed -> Time -> Time -> [(Time, Value)]
series value t start end = [(i, value i) | i <- Set.toAscList (Set.filter within instants)]
  where
    within i = start <= i && i <= end
    instants = Set.fromList ([start, end] ++ concatMap knot (breaks t) ++ [i | not (exact t), i <- grid])
    knot = \case { Bend i -> [i]; Jump i -> i : [i - second | i <= end] }
    grid = [start + k * equal 96 (end - start) | k <- [0 .. 96]]

-- * What a view shows

data Rounding = Down | Nearest | Up
  deriving (Eq, Show)

-- | A number is read as one of the steps of @[0, 1]@, and ∅ as itself.
data Observation = Observation { steps :: Integer, rounding :: Rounding }
  deriving (Eq, Show)

observe :: Observation -> Value -> Maybe Integer
observe (Observation n how) = fmap (step . (* fromInteger n))
  where step = case how of { Down -> floor; Nearest -> floor . (+ 0.5); Up -> ceiling }

-- | Off the exact fragment the SPEC asks for a bound and not for one answer.
data NextChange = ChangesAt Time | Never | Bounded
  deriving (Eq, Show)

-- | The first instant after an instant where the observed value differs. In a
-- stretch the value is a line, so once its observation differs it stays so,
-- and halving the stretch finds the first instant.
nextChange :: Observation -> Closed -> Time -> NextChange
nextChange how t now
  | not (exact t) = Bounded
  | otherwise = go (Set.toAscList (Set.fromList (snd axis + 1 : [instant b | b <- breaks t, instant b > now]))) (now + 1)
  where
    shown = observe how . meaning nothingBound t
    differs i = shown i /= shown now
    go ends begin = case ends of
      [] -> Never
      end : later
        | end <= begin -> go later begin
        | differs begin -> ChangesAt begin
        | differs (end - 1) -> ChangesAt (search begin (end - 1))
        | otherwise -> go later end
    search low high
      | high - low <= 1 = high
      | differs middle = search low middle
      | otherwise = search middle high
      where middle = (low + high) `div` 2
