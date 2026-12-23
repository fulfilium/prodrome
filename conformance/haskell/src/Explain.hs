-- | SPEC §7, "Explain": the value of each node of a term at the instant at
-- which its parent reads it, with notes.
module Explain (Explained (..), Note (..), explain, isoText) where

import Data.List (maximumBy, minimumBy, sortOn)
import Data.Ord (comparing)
import Data.Text (Text)
import qualified Data.Text as T

import Env
import Literal
import Meaning
import Term

data Explained = Explained { kind :: Text, worth :: Value, notes :: [(Text, Note)], below :: [Explained] }
  deriving (Eq, Show)

data Note = One Literal | Many [Literal] | Rows [[(Text, Literal)]] deriving (Eq, Show)

explain :: Env -> Time -> Term -> Explained
explain env now t = case layer t of
  Flat x -> node "flat" [("value", number x)] []
  Decay s e ends lead starts -> node "decay"
    ([("start", number s), ("end", number e), ("endDate", instantOf ends), ("leadUpHours", hours lead)]
      ++ [("startDate", instantOf at) | Just at <- [starts]]) []
  Curve ps -> node "curve"
    [("points", Rows [[("at", iso (pointAt q)), ("value", Float (pointValue q))] ++ [("label", Str (label q)) | label q /= ""] | q <- ps])] []
  Conj ts p -> let values = [meaning env u now | u <- ts] in node "conj"
    (("p", number p) : if null [() | Just _ <- values] then [] else
      [("certifies", One (Float (certified p [x | Just x <- values]))), ("shares", Many (map Float (shares p values)))])
    (map here ts)
  Mean ms _ -> node "mean" [] [here (member m) | m <- ms]
  Least ts -> node "least" [] (map here ts)
  Offset d u -> node "offset" [("delta", number d)] [here u]
  OffsetBy d u -> node "offsetBy" [] [here d, here u]
  Gate g b -> node "gate" [] [here g, here b]
  Importance w u -> node "importance" [("w", number w)] [here u]
  Shift d u -> node "shift" [("deltaHours", hours d)] [at' (now + d) u]
  Within width p u ->
    let instants = samples width now
        values = [meaning env u i | i <- instants]
        (share, peak) = maximumBy (comparing fst) (reverse (zip (shares p values) instants))
        given = [("p", number p), ("windowHours", hours width)]
     in if null [() | Just _ <- values] then node "within" given [here u]
        else node "within" (given ++ [("peakAt", instantOf peak), ("peakShare", number share)]) [at' peak u]
  After x anchor' u pending' _ ->
    let slid s = [at' (now - (s - anchor')) u, here pending']
     in case binding x of
          Done s | s <= now -> node "after" (after "completed" x anchor') (slid s)
          Dropped s | s <= now -> node "after" (after "cancelled" x anchor') [here u, here pending']
          _ -> node "after" (after "pending" x anchor') [here u, here pending']
  Recur x anchor' u pending' -> case lastBy id now (tendings env x) of
    Nothing -> node "recur" (recur "pending" x anchor') [here u, here pending']
    Just s -> node "recur" (recur "tended" x anchor' ++ [("tended", instantOf s), ("agoHours", hours (now - s))])
      [at' (now - (s - anchor')) u, here pending']
  Periodic width anchor' u -> let start' = cycleStart width anchor' now in
    node "periodic" [("periodHours", hours width), ("anchor", instantOf anchor'), ("cycleStart", instantOf start')] [at' (anchor' + now - start') u]
  Piecewise h ps -> let found = lastBy from now ps in
    node "piecewise" [("pieces", One (Int (toInteger (length ps)))), ("since", maybe (One (Str "")) (instantOf . from) found)]
      [here (maybe h piece found)]
  Absent -> node "absent" [] []
  Ref x -> node "ref" [("todo", One (Str x))] []
  RefIn s x -> node "refIn" [("store", One (Str s)), ("entity", One (Str x))] []
  Call d _ -> node "call" [("definition", One (Str d))] []
  Leaf _ -> node "call" [] []
  where
    node name given = Explained name (meaning env t now) (sortOn fst given)
    here = explain env now
    at' i = explain env (onAxis i)
    -- The binding with the least reading. ∅ is no reading, so it is last.
    binding x = case bindings env x of
      [] -> StillOpen
      several -> minimumBy (comparing (\b -> maybe (1, 0) ((,) (0 :: Int)) (meaning env { bindings = const [b] } t now))) several
    after bound x anchor' = [("event", One (Str x)), ("bound", One (Str bound)), ("anchor", instantOf anchor')]
    recur bound x anchor' = [("todo", One (Str x)), ("bound", One (Str bound)), ("anchor", instantOf anchor')]
    number = One . Float
    hours s = number (fromInteger s / fromInteger hour)
    instantOf = One . iso

-- | The part of a mean that each member gives. An absent member gives none.
shares :: Double -> [Value] -> [Double]
shares p values = map (/ sum parts) parts
  where parts = map (maybe 0 (\x -> fromRational (atLeast x) ** p)) values

-- | The least value that the worst member can have, given the value of the mean
-- and the count of its members: the case where every other member has 1.
certified :: Double -> [Rational] -> Double
certified p values
  | p == 0 = product xs
  | otherwise = (sum (map (** p) xs) - fromIntegral (length xs - 1)) ** (1 / p)
  where xs = map (fromRational . atLeast) values

iso :: Time -> Literal
iso = Str . isoText

isoText :: Time -> Text
isoText t = T.concat [pad 4 y, "-", pad 2 m, "-", pad 2 d, "T", pad 2 h, ":", pad 2 mi, ":", pad 2 s, if rest == [] then "" else "." <> pad 6 (sum rest)]
  where
    (y, m, d, h, mi, s, rest) = case civil t of
      a : b : c : e : f : g : more -> (a, b, c, e, f, g, more)
      _ -> (0, 0, 0, 0, 0, 0, [])
    pad n = T.justifyRight n '0' . T.pack . show
