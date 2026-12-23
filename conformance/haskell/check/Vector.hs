-- | How the checker reads a vector file, and how it compares.
--
-- A row of a vector file is a constructor with named fields. A 'Row' reads the
-- fields one by one. A field that no check reads is a failure, so a file
-- cannot hold evidence that this program passes over.
module Vector
  ( Row, row, get, may, Check, Outcome (..), expect, holds, check, failing
  , prints, listOf, optional, str, int, num, time, bool, raw, load
  ) where

import Control.Monad (ap, liftM)
import Data.Text (Text)
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8

import Literal

newtype Row a = Row { runRow :: [(Text, Literal)] -> Either Why (a, [(Text, Literal)]) }

instance Functor Row where fmap = liftM
instance Applicative Row where { pure a = Row (\fields -> Right (a, fields)); (<*>) = ap }
instance Monad Row where Row m >>= f = Row (\fields -> m fields >>= \(a, rest) -> runRow (f a) rest)

type From a = Literal -> Either Why a

-- | Read a row of the constructor @name@, whole.
row :: Text -> Row a -> From a
row name (Row reader) literal = case literal of
  Apply name' args | name == name' -> do
    (a, rest) <- reader [(key, x) | (Just key, x) <- args]
    case rest of
      [] -> Right a
      (key, _) : _ -> Left (name <> "." <> key <> " is not read")
  _ -> Left ("expected a " <> name <> ", got " <> T.take 60 (render literal))

get :: Text -> From a -> Row a
get name from = Row $ \fields -> case break ((== name) . fst) fields of
  (before, (_, x) : after) -> (\a -> (a, before ++ after)) <$> from x
  _ -> Left ("no field " <> name)

-- | A field that some rows of the file leave out.
may :: Text -> From a -> Row (Maybe a)
may name from = Row $ \fields -> case lookup name fields of
  Nothing -> Right (Nothing, fields)
  Just _ -> runRow (Just <$> get name from) fields

listOf :: From a -> From [a]
listOf from = \case Tuple xs -> traverse from xs; x -> wrong "a tuple" x

optional :: From a -> From (Maybe a)
optional from = \case None -> Right Nothing; x -> Just <$> from x

str :: From Text
str = \case Str s -> Right s; x -> wrong "a string" x

int :: From Integer
int = \case Int n -> Right n; x -> wrong "an integer" x

num :: From Double
num = \case Float x -> Right x; Int n -> Right (fromInteger n); x -> wrong "a number" x

time :: From Time
time = \case DateTime t -> Right t; x -> wrong "an instant" x

bool :: From Bool
bool = \case Bool b -> Right b; x -> wrong "a boolean" x

raw :: From Literal
raw = Right

wrong :: Text -> Literal -> Either Why a
wrong kind x = Left ("expected " <> kind <> ", got " <> T.take 60 (render x))

-- | One comparison: its place in the file, and why it fails.
data Outcome = Outcome { place :: Text, failure :: Maybe Why }

type Check = [Outcome]

expect :: (Eq a, Show a) => Text -> a -> a -> Check
expect what want got = [Outcome what (if want == got then Nothing else Just (T.pack ("has " ++ cut (show want) ++ "\n      but this program gives " ++ cut (show got))))]
  where cut s = if length s > 1200 then take 1200 s ++ "…" else s

holds :: Text -> Bool -> Check
holds what ok = [Outcome what (if ok then Nothing else Just "does not hold")]

-- | The comparisons that need a value, or the failure to have the value.
check :: Text -> Either Why a -> (a -> Check) -> Check
check what got next = case got of
  Left why -> [Outcome what (Just why)]
  Right a -> [o { place = what <> ": " <> place o } | o <- next a]

-- | Each string of a file that is itself a literal is the print of its value.
prints :: Literal -> Check
prints file = [Outcome ("the print " <> T.take 80 s) (if render x == s then Nothing else Just ("prints as " <> render x)) | s <- strings file, T.any (== '(') s, Right x <- [parse s]]
  where
    strings = \case
      Str s -> [s]
      Tuple xs -> concatMap strings xs
      Apply _ args -> concatMap (strings . snd) args
      _ -> []

failing :: Check -> [(Text, Why)]
failing outcomes = [(place o, why) | o@(Outcome _ (Just why)) <- outcomes]

load :: (Text -> Either Why Literal) -> FilePath -> IO (Either Why Literal)
load reader path = reader <$> Utf8.readFile path
