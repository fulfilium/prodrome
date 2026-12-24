{-# LANGUAGE NoFieldSelectors #-}
-- | @wasm/conformance/term-json.json@: the shape that a boundary carries a term
-- in, which SPEC §7 leaves to the boundary. The file holds terms with their
-- prints and their explanations, so this program reads the shape and compares
-- what it means.
module Json (json, termJson) where

import Control.Monad ((>=>))
import Data.Char (isDigit)
import Data.Maybe (isJust, listToMaybe)
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)
import Numeric (readHex)
import Text.ParserCombinators.ReadP
import Text.Read (readMaybe)

import Env
import Explain
import Flow
import Form hiding (Count (..), from)
import Literal
import Term (Closed)
import Terms (agree)
import Vector

-- | A JSON text as a literal: an array is a tuple, and an object with a kind is
-- the constructor of that name.
json :: Text -> Either Why Literal
json text = case readP_to_S (value <* skipSpaces <* eof) (T.unpack text) of
  [(x, "")] -> Right x
  _ -> Left "this is not JSON"

value :: ReadP Literal
value = skipSpaces *> (object <++ array <++ (Str <$> quoted) <++ word)
  where
    array = Tuple <$> listed '[' value ']'
    object = named <$> listed '{' ((,) <$> (skipSpaces *> quoted) <* mark ':' <*> value) '}'
    listed open item close = between (char open) (mark close) (item `sepBy` mark ',')
    mark c = skipSpaces *> char c
    word = munch1 (`notElem` (",]} \n" :: String)) >>= \case
      "null" -> pure None
      "true" -> pure (Bool True)
      "false" -> pure (Bool False)
      digits | all isDigit (dropWhile (== '-') digits) -> maybe pfail (pure . Int) (readMaybe digits)
             | otherwise -> maybe pfail (pure . Float) (readMaybe digits)

-- | An object: its kind is the name of the constructor.
named :: [(Text, Literal)] -> Literal
named fields = case lookup "kind" fields of
  Just (Str kind) -> Apply kind [(Just key, x) | (key, x) <- fields, key /= "kind"]
  _ -> Apply "" [(Just key, x) | (key, x) <- fields]

quoted :: ReadP Text
quoted = between (char '"') (char '"') (T.pack . concat <$> many piece)
  where
    piece = munch1 (`notElem` ("\"\\" :: String)) <++ (char '\\' *> escape)
    escape = get >>= \case
      'u' -> count 4 get >>= maybe pfail (pure . pure . toEnum . fst) . listToMaybe . readHex
      c -> pure [maybe c id (lookup c [('n', '\n'), ('t', '\t'), ('r', '\r'), ('b', '\b'), ('f', '\f')])]

-- | An object of the file, under the name that a declaration has.
data Shape = Shape
  { env :: Literal
  , term :: Print Closed
  , json :: Literal
  , explainAt :: Literal
  , explain :: Literal
  } deriving (Generic, Written)

termJson :: Literal -> Check
termJson file = check "term-json.json" (cases file) concat
  where
    cases = \case
      Apply "" [(Just "terms", Tuple shapes)] -> traverse (under >=> shapeCase) shapes
      _ -> Left "the file is an object that holds terms"
    under = \case
      Apply "" fields -> readAt form "" (Apply "Shape" fields)
      _ -> Left "a case is an object"

shapeCase :: Shape -> Either Why Check
shapeCase Shape { env = states, term = Print t, json = shape, explainAt, explain = node } = do
  env <- candidates states
  shape' <- shaped shape
  at <- iso explainAt
  explained <- explanation node
  let name = T.take 60 (printed form t)
  pure (expect (name <> ": shape") t shape' ++ agree (name <> ": explain") explained (explain env at t))

-- | An environment from its shape: the state of each todo is under its id.
candidates :: Literal -> Either Why Env
candidates = \case
  Apply _ states -> statesOf <$> traverse state states
  _ -> Left "an environment is an object"
  where
    state = \case
      (Just x, Apply kind [(_, at)]) -> Bound x <$> readAt form "" (Str kind) <*> iso at
      _ -> Left "a todo of an environment is completed or cancelled"

-- | A term from its shape, by way of its literal: the names in the shape are
-- those of the literal in another spelling, a span is in hours, and an instant
-- is a text.
shaped :: Literal -> Either Why Closed
shaped = literal >=> readAt form ""
  where
    literal = \case
      Apply kind fields -> Apply (constructor kind fields) <$> traverse part fields
      Tuple xs -> Tuple <$> traverse literal xs
      x -> Right x
    constructor "" fields = if isJust (lookup (Just "term") fields) then "Piece" else "CurvePoint"
    constructor kind _ = T.toTitle kind
    part (key, x)
      | x == None = Right (snake <$> key, None)
      | Just stem <- key >>= T.stripSuffix "Hours" = (Just (snake stem),) . TimeDelta <$> hours x
      | key `elem` map Just instants = (snake <$> key,) . DateTime <$> iso x
      | otherwise = (snake <$> key,) <$> literal x
    instants = ["at", "anchor", "endDate", "startDate"]

-- | An explanation from its shape: the terms below are under the names of their
-- fields, and every other field is a note. The value of a 'Flat' is both.
explanation :: Literal -> Either Why Explained
explanation = \case
  Apply kind fields ->
    Explained kind
      <$> (fmap toRational . listToMaybe <$> traverse (readAt (form @Double) "") (filter (/= None) (at "value")))
      <*> pure [(key, note x) | (Just key, x) <- fields, key `notElem` "terms" : single, key /= "value" || kind == "flat"]
      <*> traverse explanation (concatMap at single ++ concat [xs | Tuple xs <- at "terms"])
    where at key = [x | (Just key', x) <- fields, key == key']
  _ -> Left "an explanation is an object"
  where
    single = ["gate", "body", "term", "pending"]
    note = \case
      Tuple xs | rows@(_ : _) <- [[(key, x) | (Just key, x) <- pairs] | Apply "" pairs <- xs] -> Rows rows
               | otherwise -> Many xs
      x -> One x

-- | An instant of the form @2026-09-08T03:49:56@.
iso :: Literal -> Either Why Time
iso x = readAt text "" x >>= \s ->
  case traverse (T.unpack &. readMaybe) (T.split (`elem` ("-T:" :: String)) s) of
    Just [y, m, d, h, minute, s'] -> Right (fromCivil (y, m, d) + h * hour + (minute * 60 + s') * second)
    _ -> Left (s <> " is not an instant")

hours :: Literal -> Either Why Span
hours x = round . (* fromInteger hour) . toRational <$> readAt (form @Double) "" x
