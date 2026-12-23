-- | @wasm/conformance/term-json.json@: the shape that a boundary carries a term
-- in, which SPEC §7 leaves to the boundary. The file holds terms with their
-- prints and their explanations, so this program reads the shape and compares
-- what it means.
module Json (json, termJson) where

import Data.Char (isDigit, isSpace)
import Data.Maybe (isJust)
import Data.Text (Text)
import qualified Data.Text as T
import Numeric (readHex)

import Env
import Explain
import Folds (as)
import Form (Form (readAt), Written (form), printed, snake)
import Literal
import Term (Closed, Kernel, term)
import Terms (agree, envRow)
import Vector

-- | A JSON text as a literal: an array is a tuple, and an object with a kind is
-- the constructor of that name.
json :: Text -> Either Why Literal
json text = case value' (T.unpack text) of
  Just (x, rest) | all isSpace rest -> Right x
  _ -> Left "this is not JSON"
  where
    value' s = case dropWhile isSpace s of
      '{' : rest -> between '}' pair rest >>= \(ps, rest') -> Just (object' ps, rest')
      '[' : rest -> between ']' value' rest >>= \(xs, rest') -> Just (Tuple xs, rest')
      '"' : rest -> (\(inside, rest') -> (Str (T.pack inside), rest')) <$> quoted rest
      s' -> let (word, rest) = break (`elem` (",]} \n" :: String)) s' in case word of
        "null" -> Just (None, rest)
        "true" -> Just (Bool True, rest)
        "false" -> Just (Bool False, rest)
        _ | all isDigit (dropWhile (== '-') word), [(n, "")] <- reads word -> Just (Int n, rest)
          | [(x, "")] <- reads word -> Just (Float x, rest)
          | otherwise -> Nothing
    quoted = \case
      '"' : rest -> Just ("", rest)
      '\\' : 'u' : a : b : c : d : rest | [(n, "")] <- readHex [a, b, c, d] -> first' (toEnum n) <$> quoted rest
      '\\' : c : rest -> first' (maybe c id (lookup c [('n', '\n'), ('t', '\t'), ('r', '\r'), ('b', '\b'), ('f', '\f')])) <$> quoted rest
      c : rest -> first' c <$> quoted rest
      "" -> Nothing
      where first' c (inside, rest) = (c : inside, rest)
    pair s = value' s >>= \case
      (Str key, rest) | ':' : rest' <- dropWhile isSpace rest -> value' rest' >>= \(x, rest'') -> Just ((key, x), rest'')
      _ -> Nothing
    between close item s = case dropWhile isSpace s of
      c : rest | c == close -> Just ([], rest)
      _ -> item s >>= \(x, rest) -> case dropWhile isSpace rest of
        ',' : rest' -> between close item rest' >>= \(xs, rest'') -> Just (x : xs, rest'')
        c : rest' | c == close -> Just ([x], rest')
        _ -> Nothing
    object' ps = Apply (case lookup "kind" ps of Just (Str k) -> k; _ -> "") [(Just key, x) | (key, x) <- ps, key /= "kind" || not (isKind x)]
    isKind = \case Str _ -> True; _ -> False

termJson :: Literal -> Check
termJson file = check "term-json.json" (row "" (get "terms" (listOf (row "" (do
  env <- get "env" states
  t <- get "term" (as (term @Kernel))
  shape <- get "json" shaped
  at <- get "explain_at" iso'
  explained <- get "explain" explanation
  let name = T.take 60 (printed form t)
  pure (expect (name <> ": shape") t shape ++ agree (name <> ": explain") explained (explain env at t)))))) file) concat
  where
    states = \case
      Apply _ rows -> envRow <$> traverse one rows
      _ -> Left "an environment is an object"
    one = \case
      (Just x, Apply "Completed" [(_, at)]) -> (,) x . Done <$> iso' at
      (Just x, Apply "Cancelled" [(_, at)]) -> (,) x . Dropped <$> iso' at
      _ -> Left "a todo of an environment is completed or cancelled"

-- | A term from its shape, by way of its literal: the names in the shape are
-- those of the literal in another spelling, a span is in hours, and an instant
-- is a text.
shaped :: Literal -> Either Why Closed
shaped shape = literal shape >>= readAt form ""
  where
    literal = \case
      Apply kind' fields -> Apply (constructor kind' fields) <$> traverse part fields
      Tuple xs -> Tuple <$> traverse literal xs
      x -> Right x
    constructor "" fields = if isJust (lookup (Just "term") fields) then "Piece" else "CurvePoint"
    constructor kind' _ = T.toTitle kind'
    part (key, x)
      | x == None = Right (snake <$> key, None)
      | Just stem <- key >>= T.stripSuffix "Hours" = (Just (snake stem),) . TimeDelta <$> hours x
      | key `elem` map Just ["at", "anchor", "endDate", "startDate"] = (snake <$> key,) . DateTime <$> iso' x
      | otherwise = (snake <$> key,) <$> literal x

-- | An explanation from its shape: the terms below are under the names of their
-- fields, and every other field is a note.
explanation :: Literal -> Either Why Explained
explanation = \case
  Apply kind' fields -> do
    let named key = [x | (Just key', x) <- fields, key == key']
        beneath = concatMap named ["gate", "body", "term", "pending"] ++ concat [xs | Tuple xs <- named "terms"]
    worth' <- traverse num (filter (/= None) (named "value"))
    Explained kind' (case worth' of v : _ -> Just (toRational v); [] -> Nothing)
      [(key, note x) | (Just key, x) <- fields, key `notElem` ["gate", "body", "term", "pending", "terms"], key /= "value" || kind' == "flat"]
      <$> traverse explanation beneath
  _ -> Left "an explanation is an object"
  where
    note = \case
      Tuple xs | ps@(_ : _) <- [[(key, x) | (Just key, x) <- pairs] | Apply "" pairs <- xs] -> Rows ps
               | otherwise -> Many xs
      x -> One x

iso' :: Literal -> Either Why Time
iso' x = str x >>= \s -> case traverse (parse . strip) (T.split (`elem` ("-T:" :: String)) s) of
  Right parts | [Int y, Int m, Int d, Int h, Int mi, Int s'] <- parts -> Right (fromCivil (y, m, d) + h * hour + (mi * 60 + s') * second)
  _ -> Left (s <> " is not an instant")
  where strip part = let short = T.dropWhile (== '0') part in if T.null short then "0" else short

hours :: Literal -> Either Why Span
hours x = round . (* fromInteger hour) . toRational <$> num x
