{-# LANGUAGE NoFieldSelectors #-}
-- | How the checker reads a vector file, and how it compares.
--
-- A row of a vector file is a constructor with named fields, so the
-- declaration of a record reads it, as in @src/Form.hs@. A field that the
-- declaration does not name is a failure, so a file cannot hold evidence that
-- this program passes over. A name with a line in front, such as @_policy@, is
-- a field that the program reads and compares with nothing.
module Vector
  ( Check, Outcome (..), rows, expect, near, holds, check, failing, prints
  , Print (..), Held (..), Worth (..), State (..), stands, statesOf
  ) where

import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)
import Generics.SOP (All)

import Definition (Defined)
import Env
import Event (Event, event)
import Flow
import Form
import Literal
import Meaning (Value)
import Object (Object)
import Term (Piecewise, term)
import Union

-- | One comparison: its place in the file, and why it fails.
data Outcome = Outcome { place :: Text, failure :: Maybe Why }

type Check = [Outcome]

-- | The comparisons of a file, from the value that its declaration reads.
rows :: Written file => Text -> (file -> Check) -> Literal -> Check
rows name one file = check name (readAt form "" file) one

expect :: (Eq a, Show a) => Text -> a -> a -> Check
expect what want got = [Outcome what (if want == got then Nothing else Just differ)]
  where
    differ = T.concat ["has ", cut want, "\n      but this program gives ", cut got]
    cut a = let s = T.pack (show a) in if T.length s > 1200 then T.take 1200 s <> "…" else s

-- | SPEC §9: a value agrees within 1e-9.
near :: Text -> Maybe Double -> Value -> Check
near name want got = case (want, got) of
  (Just x, Just y) | abs (toRational x - y) <= 1e-9 -> holds name True
  _ -> expect name want (fromRational <$> got)

holds :: Text -> Bool -> Check
holds what ok = [Outcome what (if ok then Nothing else Just "does not hold")]

-- | The comparisons that need a value, or the failure to have the value.
check :: Text -> Either Why a -> (a -> Check) -> Check
check what got next = case got of
  Left why -> [Outcome what (Just why)]
  Right a -> [o { place = what <> ": " <> o.place } | o <- next a]

failing :: Check -> [(Text, Why)]
failing outcomes = [(place, why) | Outcome place (Just why) <- outcomes]

-- | Each string of a file that is itself a literal is the print of its value.
prints :: Literal -> Check
prints file =
  [ Outcome ("the print " <> T.take 80 s) (if render x == s then Nothing else Just ("prints as " <> render x))
  | s <- strings file, T.any (== '(') s, Right x <- [parse s] ]
  where
    strings = \case
      Str s -> [s]
      Tuple xs -> concatMap strings xs
      Apply _ args -> concatMap (snd &. strings) args
      _ -> []

-- * What more than one file holds

-- | A value that a file holds as a string, which is its canonical print.
newtype Print a = Print a deriving newtype (Eq, Show)

instance Held a => Written (Print a) where
  form = Form (\(Print a) -> Str (printed held a)) \place x -> do
    given <- readAt form place x
    a <- parsed held given
    if printed held a == given
      then Right (Print a)
      else Left (T.concat ["the print differs: ", given, " and ", printed held a])

-- | The form of a value in a print.
class Held a where
  held :: Form a
  default held :: Written a => Form a
  held = form

instance Held Literal
instance Held Object
instance Held Defined
instance Held Event where held = event
instance (All Functor fs, Piecewise :< fs, Eq (Tree fs), Written (Tree fs)) => Held (Tree fs) where
  held = term

-- | A value of a todo: a number, or @'absent'@.
newtype Worth = Worth (Maybe Double)
  deriving newtype (Eq, Show)

instance Written Worth where
  form = Form (\(Worth v) -> maybe (Str "absent") (write form) v) \place -> \case
    Str "absent" -> Right (Worth Nothing)
    x -> Worth . Just <$> readAt form place x

-- | A candidate of the state of a todo.
data State = Open { todo :: Text } | Bound { todo :: Text, kind :: Closing, at :: Time }
  deriving (Generic, Written)

data Closing = Completed | Cancelled deriving (Eq, Show, Bounded, Enum)

-- | The files write the name of the constructor as it is.
instance Written Closing where
  form = Form (show &. T.pack &. Str) \place x ->
    maybe (Left (place <> " must be Completed or Cancelled")) Right (lookup x [(Str (T.pack (show c)), c) | c <- [minBound ..]])

stands :: State -> (Text, Binding)
stands = \case
  Open x -> (x, StillOpen)
  Bound x Completed t -> (x, Done t)
  Bound x Cancelled t -> (x, Dropped t)

-- | The environment that some candidates make.
statesOf :: [State] -> Env
statesOf states = nothingBound { bindings = \x -> [b | (x', b) <- map stands states, x == x'] }
