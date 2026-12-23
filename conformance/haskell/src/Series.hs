-- | SPEC §7: the breakpoints of a term, its series, and the next change of
-- what a view shows.
module Series (exact, breaks, Break (..), instant, series, Rounding (..), Observation (..), observe, NextChange (..), nextChange) where

import Data.List (tails)
import Data.Maybe (isJust)
import qualified Data.Set as Set

import Env (nothingBound)
import Literal (Time, second)
import Meaning
import Term

-- | Where the line of a term bends, and where its value jumps.
data Break = Bend Time | Jump Time
  deriving (Eq, Ord, Show)

instant :: Break -> Time
instant = \case { Bend t -> t; Jump t -> t }

-- | The exact fragment: between two breakpoints the term is a line.
exact :: Term -> Bool
exact t = steady t || case layer t of
  Decay {} -> True
  Curve _ -> True
  Offset _ inner -> exact inner
  Shift _ inner -> exact inner
  OffsetBy d inner -> isJust (moving d inner)
  Least members -> all exact members
  Piecewise h ps -> all exact (h : map piece ps)
  _ -> False

-- | The part of an 'OffsetBy' that moves, where the other part is constant and
-- this one is exact.
moving :: Term -> Term -> Maybe Term
moving d inner
  | steady d, exact inner = Just inner
  | steady inner, exact d = Just d
  | otherwise = Nothing

-- | A composite of constants, read at the instant of the reading alone.
steady :: Term -> Bool
steady t = case layer t of
  Flat _ -> True
  Absent -> True
  Conj ts _ -> all steady ts
  Least ts -> all steady ts
  Mean ms _ -> all (steady . member) ms
  Offset _ inner -> steady inner
  OffsetBy d inner -> steady d && steady inner
  Gate g b -> steady g && steady b
  Importance _ inner -> steady inner
  _ -> False

-- | The breakpoints. A schedule has those of each piece, in force or not. A
-- term outside the exact fragment has none of its own.
breaks :: Term -> [Break]
breaks t
  | steady t = []
  | otherwise = case layer t of
      Decay _ _ ends lead starts -> Jump (onAxis (ends - lead)) : Bend ends : maybe [] (pure . Jump) starts
      Curve ps -> map (Bend . pointAt) ps
      Offset _ inner | exact inner -> breaks inner
      OffsetBy d inner -> maybe [] breaks (moving d inner)
      Shift d inner | exact inner -> map (moved (negate d)) (breaks inner)
      Piecewise h ps -> map (Jump . from) ps ++ concatMap breaks (h : map piece ps)
      Least members | exact t -> let own = concatMap breaks members in own ++ crossings members (map instant own)
      _ -> []
  where
    moved d = \case { Bend i -> Bend (onAxis (i + d)); Jump i -> Jump (onAxis (i + d)) }

-- | The whole microsecond nearest to each instant where the lines of two
-- members cross, inside each stretch between two breakpoints.
crossings :: [Term] -> [Time] -> [Break]
crossings members own =
  [ Bend (a + floor (x + 1 / 2))
  | (a, b) <- zip edges (drop 1 edges), b - a > 1
  , f : others <- tails [meaning nothingBound m | m <- members], g <- others
  , Just d0 <- [(-) <$> f a <*> g a], Just d1 <- [(-) <$> f (b - 1) <*> g (b - 1)], d0 /= d1
  , let x = d0 * fromInteger (b - 1 - a) / (d0 - d1), x > 0, x < fromInteger (b - a) ]
  where edges = Set.toAscList (Set.fromList (fst axis : snd axis : own))

-- | The knots over a window: its two ends, each breakpoint inside, and the
-- second before each jump. A term that is not exact has 97 equally spaced
-- samples besides.
series :: (Time -> Value) -> Term -> Time -> Time -> [(Time, Value)]
series value t start end = [(i, value i) | i <- Set.toAscList (Set.filter inside instants)]
  where
    inside i = start <= i && i <= end
    instants = Set.fromList ([start, end] ++ concatMap knots (breaks t) ++ [i | not (exact t), i <- grid])
    knots = \case { Bend i -> [i]; Jump i -> i : [i - second | i <= end] }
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
nextChange :: Observation -> Term -> Time -> NextChange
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
