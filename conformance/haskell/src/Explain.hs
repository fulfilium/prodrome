-- | SPEC §7, "Explain": the value of each node of a term at the instant at
-- which its parent reads it, with notes.
module Explain (Explained (..), Note (..), explain, isoText) where

import Data.Foldable (toList)
import Data.List (maximumBy, minimumBy, sortOn)
import Data.Maybe (catMaybes, isNothing)
import Data.Ord (comparing)
import Data.Proxy (Proxy (..))
import Data.Text (Text)
import qualified Data.Text as T
import Data.Typeable (Typeable, tyConName, typeRep, typeRepTyCon)

import Env
import Literal
import Meaning
import Term
import Union (over)

data Explained = Explained { kind :: Text, worth :: Value, notes :: [(Text, Note)], below :: [Explained] }
  deriving (Eq, Show)

data Note = One Literal | Many [Literal] | Rows [[(Text, Literal)]] deriving (Eq, Show)

-- | A decoration of the term: each node has the meaning that 'means' gives it
-- from the values of its children.
explain :: Env -> Time -> Closed -> Explained
explain env now t = cata (over @Explains explained) t now
  where
    explained :: Explains f => f (Time -> Explained) -> Time -> Explained
    explained shape at = Explained
      { kind = kindOf shape
      , worth = means env (fmap worth <$> shape) at
      , notes = sortOn fst (noted env (fmap worth <$> shape) at)
      , below = shown env shape at
      }

-- | What a shape shows of itself, and which children it shows at which
-- instants. By default it shows each child at the instant of the reading.
class (Means f, Foldable f, Typeable f) => Explains f where
  noted :: Env -> f (Time -> Value) -> Time -> [(Text, Note)]
  noted _ _ _ = []

  shown :: Env -> f (Time -> Explained) -> Time -> [Explained]
  shown _ shape now = ($ now) <$> toList shape

-- | The name of a shape, with a small first letter.
kindOf :: forall f a. Typeable f => f a -> Text
kindOf _ = T.toLower (T.take 1 name) <> T.drop 1 name
  where name = T.pack (tyConName (typeRepTyCon (typeRep (Proxy @f))))

instance Explains Absent
instance Explains Mean
instance Explains Least
instance Explains OffsetBy
instance Explains Gate

instance Explains Flat where
  noted _ (Flat x) _ = [("value", number x)]

instance Explains Offset where
  noted _ (Offset d _) _ = [("delta", number d)]

instance Explains Importance where
  noted _ (Importance w _) _ = [("w", number w)]

instance Explains Decay where
  noted _ (Decay s e end (LeadUp (Length lead)) start) _ =
    [("start", number s), ("end", number e), ("endDate", instantOf end), ("leadUpHours", hours lead)]
      ++ [("startDate", instantOf at) | at <- toList start]

instance Explains Curve where
  noted _ (Curve points) _ = [("points", Rows (rowOf <$> toList points))]
    where
      rowOf (CurvePoint at value (Label label)) =
        [("at", iso at), ("value", Float (realToFrac value))] ++ [("label", Str label) | label /= ""]

instance Explains Conj where
  noted _ (Conj ts (Sharpness p)) now = ("p", number p) : case catMaybes values of
    [] -> []
    some -> [("certifies", One (Float (certified p some))), ("shares", Many (Float <$> shares p values))]
    where values = ($ now) <$> ts

instance Explains Shift where
  noted _ (Shift (Reach d) _) _ = [("deltaHours", hours d)]
  shown _ (Shift (Reach d) t) now = [t (onAxis (now + d))]

-- | The sample with the greatest share is the peak. A window without a value
-- has none.
instance Explains Within where
  noted _ (Within (Length width) (Power p) t) now = [("p", number p), ("windowHours", hours width)]
    ++ concat [ [("peakAt", instantOf at), ("peakShare", number share)]
              | (share, at) <- toList (peak (Length width) p t now) ]
  shown _ (Within width (Power p) t) now = [t (maybe now snd (peak width p (worth . t) now))]

peak :: Length -> Double -> (Time -> Value) -> Time -> Maybe (Double, Time)
peak width p t now
  | null (catMaybes values) = Nothing
  | otherwise = Just (maximumBy (comparing fst) (reverse (zip (shares p values) instants)))
  where
    instants = samples width now
    values = t <$> instants

instance Explains After where
  noted env shape@(After (EventName x) anchor _ _ _) now =
    [("event", One (Str x)), ("bound", One (Str bound)), ("anchor", instantOf anchor)]
    where bound = case leading env shape now of
            Done _ -> "completed"
            Dropped _ -> "cancelled"
            StillOpen -> "pending"
  shown env shape@(After _ anchor t pending _) now = [t moved, pending now]
    where moved = case leading env (fmap worth <$> shape) now of
            Done at -> onAxis (now - (at - anchor))
            Dropped _ -> now
            StillOpen -> now

-- | The binding with the least reading, which is open until its instant. ∅ is
-- no reading, so it is last.
leading :: Env -> After (Time -> Value) -> Time -> Binding
leading env shape@(After (EventName x) _ _ _ _) now = case bindings env x of
  [] -> StillOpen
  several -> begun (minimumBy (comparing (rank . readUnder shape now)) several)
  where
    rank value = (isNothing value, value)
    begun = \case
      Done at | at > now -> StillOpen
      Dropped at | at > now -> StillOpen
      binding -> binding

instance Explains Recur where
  noted env (Recur (TodoId x) anchor _ _) now =
    [("todo", One (Str x)), ("anchor", instantOf anchor)] ++ case lastBy id now (tendings env x) of
      Nothing -> [("bound", One (Str "pending"))]
      Just s -> [("bound", One (Str "tended")), ("tended", instantOf s), ("agoHours", hours (now - s))]
  shown env (Recur (TodoId x) anchor t pending) now =
    [maybe (t now) tended (lastBy id now (tendings env x)), pending now]
    where tended s = t (onAxis (now - (s - anchor)))

instance Explains Periodic where
  noted _ (Periodic period@(Length width) anchor _) now =
    [ ("periodHours", hours width), ("anchor", instantOf anchor)
    , ("cycleStart", instantOf (cycleStart period anchor now)) ]
  shown _ (Periodic period anchor t) now = [t (onAxis (anchor + now - cycleStart period anchor now))]

instance Explains Piecewise where
  noted _ (Piecewise _ (Rising ps)) now =
    [ ("pieces", One (Int (toInteger (length ps))))
    , ("since", maybe (One (Str "")) (instantOf . (.at)) (lastBy (.at) now ps))]
  shown _ (Piecewise h (Rising ps)) now = [maybe h (.term) (lastBy (.at) now ps) now]

number :: Real a => a -> Note
number = One . Float . realToFrac

hours :: Span -> Note
hours s = number (fromInteger s / fromInteger hour :: Double)

instantOf :: Time -> Note
instantOf = One . iso

-- | The part of a mean that each member gives. An absent member gives none.
shares :: Real p => p -> [Value] -> [Double]
shares p values = map (/ sum parts) parts
  where parts = map (maybe 0 (\x -> fromRational (atLeast x) ** realToFrac p)) values

-- | The least value that the worst member can have, given the value of the mean
-- and the count of its members: the case where every other member has 1.
certified :: Exponent -> [Rational] -> Double
certified (Exponent p) values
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
