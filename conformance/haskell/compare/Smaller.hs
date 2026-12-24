-- | How a script that shows a difference gets smaller.
module Smaller (smaller, shrunk) where

import Data.Either (isRight)
import Data.List (nub)
import Test.QuickCheck (shrinkList)

import Definition
import Fold (Schema (events))
import Form
import Literal
import Script
import Term
import Todo (todos)

-- | The least script on a path of smaller ones that all differ, with what
-- differs.
shrunk :: (Script -> IO [difference]) -> Script -> IO (Script, [difference])
shrunk differs s = differs s >>= descend s
  where
    descend s' found = go (smaller s')
      where
        go [] = pure (s', found)
        go (c : cs) = differs c >>= \case
          [] -> go cs
          found' -> descend c found'

-- | The scripts that are one step smaller: an act less, a simpler write, or a
-- simpler question.
smaller :: Script -> [Script]
smaller s = concat
  [ [s { acts = as } | as <- shrinkList act s.acts]
  , [s { damage = ds } | ds <- shrinkList (const []) s.damage]
  , [s { doubted = False } | s.doubted]
  , [s { asked = t } | t <- simplerTime s.asked]
  ]
  where
    act = \case
      Say side w -> [Say Here w | side == There] ++ (Say side <$> simplerWrite w)
      Meet side -> [Meet Here | side == There]
      Attest side -> [Attest Here | side == There]

simplerWrite :: Write -> [Write]
simplerWrite = \case
  Writes n e -> Writes n <$> through todos.events e
  Defines n d -> Defines n <$> through definitions.events d

-- | The smaller values of a type are those of its literal that it admits.
through :: Eq a => Form a -> a -> [a]
through form' a = [a' | x <- simpler (write form' a), Right a' <- [readAt form' "" x], a' /= a]

-- | A literal with one of its parts simpler, or with a part in its place.
simpler :: Literal -> [Literal]
simpler = \case
  Apply c fields | c /= "Arg" -> concat
    [ [inner | not (holdsTerm c), (_, inner@(Apply _ _)) <- fields]
    , [inner | (_, Tuple xs) <- fields, x <- xs, inner <- termsOf x]
    , [Apply "Flat" [(Just "value", Float 0.5)] | c `notElem` ["Flat", "Absent"], isTerm (Apply c fields)]
    , [Apply c (before ++ (key, x') : after) | (before, (key, x) : after) <- splits fields, x' <- simpler x]
    ]
  Tuple xs -> Tuple <$> shrinkList simpler xs
  Float x -> Float <$> filter (`plainer` x) (plain ++ [rounded x])
  DateTime t -> DateTime <$> simplerTime t
  TimeDelta t -> TimeDelta <$> [u | u <- [day, 2 * day, t `div` day * day], abs u < abs t]
  Str "bob" -> [Str "ada"]
  Str "why" -> [Str ""]
  _ -> []
  where
    rounded x = fromIntegral (round (x * 10) :: Integer) / 10
    holdsTerm = (`elem` ["Piece", "Member"])
    termsOf = \case
      Apply c ys | holdsTerm c -> map snd ys
      x -> [x]
    isTerm = isRight . readAt (form @Term) ""
    splits xs = [splitAt n xs | n <- [0 .. length xs - 1]]

-- | The plain numbers, the plainest first.
plain :: [Double]
plain = [0.5, 0, 1, -4]

plainer :: Double -> Double -> Bool
plainer y x = case (lookup y ranks, lookup x ranks) of
  (Just i, Just j) -> i < j
  (Just _, Nothing) -> True
  _ -> length (show y) < length (show x)
  where ranks = zip plain [0 :: Int ..]

simplerTime :: Time -> [Time]
simplerTime t = nub (filter (\u -> origin <= u && u < t) times)
  where
    origin = fromCivil (2026, 1, 1)
    since = t - origin
    times = [origin, origin + days (since `div` 2), origin + days since, t - day]
    days u = u `div` day * day
