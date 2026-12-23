-- | SPEC §2: values and the literal grammar.
--
-- A 'Literal' is the abstract value of one expression. 'render' is its
-- canonical print, and 'parse' reads each expression of the grammar.
module Literal
  ( Literal (..), Arg, Time, Span, Why, constructorOf, mentions
  , render, renderWith, renderFloat, parse, nests, nesting
  , printable, printableDigest, sha256
  , fromCivil, civil, second, hour, day, hex
  ) where

import Control.Monad (ap, liftM)
import qualified Crypto.Hash.SHA256 as SHA256
import qualified Data.ByteString as B
import Data.Char
import Data.List (dropWhileEnd)
import Data.Maybe (fromMaybe, listToMaybe)
import Data.Ratio ((%))
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import Numeric (readHex, showHex)

-- | An instant: whole microseconds from 1970-01-01T00:00:00.
type Time = Integer

-- | A difference of instants, in microseconds.
type Span = Integer

-- | The sentence of a refusal.
type Why = Text

data Literal
  = None
  | Bool Bool
  | Int Integer
  | Float Double
  | Str Text
  | DateTime Time
  | TimeDelta Span
  | Tuple [Literal]
  | Apply Text [Arg]
  deriving (Eq, Ord, Show)

-- | An argument, with its keyword when it has one. A print has every keyword.
type Arg = (Maybe Text, Literal)

-- | The name of the constructor of a literal, empty where it has none.
constructorOf :: Literal -> Text
constructorOf = \case Apply name _ -> name; _ -> ""

-- | Whether a literal holds a constructor.
mentions :: Text -> Literal -> Bool
mentions name = \case
  Apply name' args -> name == name' || any (mentions name . snd) args
  Tuple xs -> any (mentions name) xs
  _ -> False

second, hour, day :: Span
second = 1000000
hour = 3600 * second
day = 24 * hour

-- * Printing

render :: Literal -> Text
render = renderWith (const Nothing)

-- | The print, where some literals have words of their own.
renderWith :: (Literal -> Maybe Text) -> Literal -> Text
renderWith ownWords literal = fromMaybe (case literal of
  None -> "None"
  Bool b -> T.pack (show b)
  Int n -> T.pack (show n)
  Float x -> T.pack (renderFloat x)
  Str s -> renderText s
  DateTime t -> call "datetime" (map (T.pack . show) (civil t))
  TimeDelta s -> call "timedelta" [T.pack (name ++ "=" ++ show n) | (name, n) <- parts s, n /= 0]
  Tuple [x] -> T.concat ["(", again x, ",)"]
  Tuple xs -> call "" (map again xs)
  Apply name args -> call (T.unpack name) [maybe T.empty (`T.snoc` '=') key <> again x | (key, x) <- args]) (ownWords literal)
  where
    again = renderWith ownWords
    call name args = T.pack name <> "(" <> T.intercalate ", " args <> ")"
    parts s =
      let (days, rest) = s `divMod` day
          (seconds, micros) = rest `divMod` second
       in [("days", days), ("seconds", seconds), ("microseconds", micros)]

-- | @(d, k)@ is the decimal @d × 10^k@ with the fewest digits that reads back
-- as the number, and the nearest to the number among those.
shortest :: Double -> (Integer, Int)
shortest x = search 1
  where
    exact = toRational x
    search n = maybe (search (n + 1)) id (listToMaybe (candidates n))
    size = until (\e -> exact < 10 ^^ e) (+ 1) (floor (logBase 10 x) :: Int)
    candidates n =
      let k = size - n
          low = floor (exact / 10 ^^ k)
          near = if exact / 10 ^^ k - fromInteger low <= 1 % 2 then [low, low + 1] else [low + 1, low]
       in [(d, k) | d <- near, fromRational (fromInteger d * 10 ^^ k) == x]

-- | Python's @repr@ of a finite float.
renderFloat :: Double -> String
renderFloat x
  | x < 0 || isNegativeZero x = '-' : renderFloat (negate x)
  | x == 0 = "0.0"
  | power < -4 || power >= 16 = take 1 digits ++ fraction (drop 1 digits) ++ 'e' : signed
  | power < 0 = "0." ++ replicate (-power - 1) '0' ++ digits
  | length digits <= power + 1 = digits ++ replicate (power + 1 - length digits) '0' ++ ".0"
  | otherwise = take (power + 1) digits ++ fraction (drop (power + 1) digits)
  where
    (d, k) = shortest x
    power = length (show d) - 1 + k -- the decimal exponent of the first digit
    digits = dropWhileEnd (== '0') (show d)
    fraction rest = if null rest then "" else '.' : rest
    signed = (if power < 0 then '-' else '+') : pad 2 (show (abs power))

renderText :: Text -> Text
renderText s = T.concat [T.singleton quote, T.concatMap (T.pack . escape) s, T.singleton quote]
  where
    quote = if T.any (== '\'') s && not (T.any (== '"') s) then '"' else '\''
    escape c
      | c == '\\' || c == quote = ['\\', c]
      | c == '\n' = "\\n"
      | c == '\r' = "\\r"
      | c == '\t' = "\\t"
      | printable c = [c]
      | c < '\x100' = "\\x" ++ pad 2 (hex (ord c))
      | c < '\x10000' = "\\u" ++ pad 4 (hex (ord c))
      | otherwise = "\\U" ++ pad 8 (hex (ord c))

among :: Char -> String -> Bool
among = elem

pad :: Int -> String -> String
pad n s = replicate (n - length s) '0' ++ s

hex :: Integral a => a -> String
hex n = showHex (toInteger n) ""

-- | The printable set. The compiler's Unicode data decides it here, and the
-- checker compares 'printableDigest' with the digest that the SPEC fixes, so
-- data of another Unicode version stops the checker.
printable :: Char -> Bool
printable c = c == ' ' || generalCategory c `notElem`
  [Control, Format, Surrogate, PrivateUse, NotAssigned, LineSeparator, ParagraphSeparator, Space]

printableDigest :: Text
printableDigest = sha256 (T.unlines [T.pack (code a ++ ".." ++ code b) | (a, b) <- ranges (filter (printable . chr) [0 .. 0x10FFFF])])
  where
    code = pad 4 . map toUpper . hex
    ranges = foldr widen []
    widen n ((a, b) : rest) | a == n + 1 = (n, b) : rest
    widen n rest = (n, n) : rest

-- | The name of a text (SPEC §3): the SHA-256 of its UTF-8 bytes, in hex.
sha256 :: Text -> Text
sha256 = T.pack . concatMap (pad 2 . hex) . B.unpack . SHA256.hash . encodeUtf8

-- * Parsing

-- | A parser reads a prefix of its input.
newtype Parser a = Parser { runParser :: Text -> Either Why (a, Text) }

instance Functor Parser where fmap = liftM
instance Applicative Parser where { pure a = Parser (\s -> Right (a, s)); (<*>) = ap }
instance Monad Parser where Parser p >>= f = Parser (\s -> p s >>= \(a, rest) -> runParser (f a) rest)

refuse :: String -> Parser a
refuse why = Parser (\s -> Left (T.pack (why ++ " at " ++ show (T.take 24 s))))

peek :: Parser (Maybe Char)
peek = Parser (\s -> Right (fst <$> T.uncons s, s))

-- | The longest prefix whose characters satisfy the predicate.
while :: (Char -> Bool) -> Parser Text
while p = Parser (Right . T.span p)

-- | One token, and the blanks and the comments after it.
token :: Parser a -> Parser a
token p = p <* Parser (\s -> Right ((), skip s))
  where
    skip s = case T.uncons (T.dropWhile isBlank s) of
      Just ('#', rest) -> skip (T.dropWhile (/= '\n') rest)
      _ -> T.dropWhile isBlank s
    isBlank c = c `among` " \n\r\t"

symbol :: Char -> Parser ()
symbol c = token $ Parser $ \s -> case T.uncons s of
  Just (d, rest) | d == c -> Right ((), rest)
  _ -> Left (T.pack ("expected " ++ show c ++ " at " ++ show (T.take 24 s)))

-- | Read one expression.
parse :: Text -> Either Why Literal
parse text = do
  (literal, rest) <- runParser (token (pure ()) *> expression 0) text
  if T.null rest then Right literal else Left ("text after the expression: " <> T.take 24 rest)

-- | How many levels a literal has below its outermost expression.
nests :: Literal -> Int
nests = \case
  Tuple xs -> under xs
  Apply _ args -> under (map snd args)
  _ -> 0
  where under xs = maximum (0 : [1 + nests x | x <- xs])

-- | The deepest level that the parser reads.
nesting :: Int
nesting = 128

expression :: Int -> Parser Literal
expression level
  | level > nesting = refuse ("the literal nests deeper than " ++ show nesting ++ " levels")
  | otherwise = peek >>= \next -> case next of
      Just '(' -> symbol '(' *> (tuple <$> members (expression (level + 1)))
      Just c
        | c == '\'' || c == '"' -> token (Str . T.pack <$> quoted)
        | c == '-' || isDigit c -> token (while (\d -> isAlphaNum d || d `among` "+-.") >>= number)
        | isAlpha c || c == '_' -> token (while (\d -> isAlphaNum d || d == '_')) >>= named level
      _ -> refuse "expected an expression"
  where
    tuple ([x], False) = x
    tuple (xs, _) = Tuple xs

-- | The members up to the closing parenthesis, and whether the last one had a comma.
members :: Parser a -> Parser ([a], Bool)
members item = peek >>= \next -> case next of
  Just ')' -> symbol ')' >> pure ([], True)
  _ -> do
    x <- item
    after <- peek
    case after of
      Just ',' -> symbol ',' >> (\(xs, comma) -> (x : xs, comma)) <$> members item
      _ -> symbol ')' >> pure ([x], False)

named :: Int -> Text -> Parser Literal
named level name = case T.unpack name of
  "None" -> pure None
  "True" -> pure (Bool True)
  "False" -> pure (Bool False)
  "datetime" -> arguments >>= dateTime . traverse whole
  "timedelta" -> arguments >>= timeDelta
  _ -> Apply name <$> arguments
  where
    arguments = symbol '(' *> (fst <$> members argument)
    argument = do
      keyword <- Parser (Right . key)
      (,) keyword <$> expression (level + 1)
    -- A name with an equals sign after it is a keyword.
    key s = case T.span (\d -> isAlphaNum d || d == '_') s of
      (word, rest) | Just ('=', value) <- T.uncons (T.dropWhile (== ' ') rest), not (T.null word) -> (Just word, T.dropWhile (== ' ') value)
      _ -> (Nothing, s)
    whole (Nothing, Int n) = Just n
    whole _ = Nothing
    dateTime parts = case parts of
      Just (y : m : d : rest)
        | length rest <= 4, y >= 1, y <= 9999, and (zipWith within rest [23, 59, 59, 999999])
        , let t = fromCivil (y, m, d) + sum (zipWith (*) rest [hour, 60 * second, second, 1])
        , take 3 (civil t) == [y, m, d] -> pure (DateTime t)
      _ -> refuse "not an instant"
    within n most = n >= 0 && n <= most
    timeDelta args = maybe (refuse "not a span") (pure . TimeDelta . sum) (traverse part args)
    part (Just unit, Int n) = (n *) <$> lookup (T.unpack unit) [("days", day), ("seconds", second), ("microseconds", 1)]
    part _ = Nothing

number :: Text -> Parser Literal
number text
  | T.all isDigit digits, not (T.null digits) = pure (Int (read (T.unpack text)))
  | [(x, "")] <- reads (T.unpack (T.filter (/= '+') text)), not (isInfinite x) = pure (Float x)
  | otherwise = refuse ("not a number: " ++ T.unpack text)
  where digits = maybe text id (T.stripPrefix "-" text)

quoted :: Parser String
quoted = Parser $ \s -> let (quote, rest) = (T.head s, T.tail s) in go quote rest
  where
    go quote s = case T.uncons s of
      Just (c, rest)
        | c == quote -> Right ("", rest)
        | c == '\\', Just (e, after) <- T.uncons rest -> escaped quote e after
        | c /= '\\' && c /= '\n' -> cons c (go quote rest)
      _ -> Left "a text without an end"
    cons c = fmap (\(cs, rest) -> (c : cs, rest))
    escaped quote e rest
      | Just c <- lookup e (zip "nrt\\'\"" "\n\r\t\\'\"") = cons c (go quote rest)
      | Just n <- lookup e [('x', 2), ('u', 4), ('U', 8)]
      , (digits, after) <- T.splitAt n rest
      , T.length digits == n, [(code, "")] <- readHex (T.unpack digits)
      , code <= 0x10FFFF, generalCategory (chr code) /= Surrogate = cons (chr code) (go quote after)
      | otherwise = Left (T.pack ("an unknown escape: \\" ++ [e]))

-- * The civil calendar

-- | The first microsecond of a day of the proleptic Gregorian calendar.
fromCivil :: (Integer, Integer, Integer) -> Time
fromCivil (y, m, d) = day * (365 * y' + y' `div` 4 - y' `div` 100 + y' `div` 400 + (153 * m' + 2) `div` 5 + d - 1 - 719468)
  where -- A year that starts in March has its leap day last.
    y' = if m <= 2 then y - 1 else y
    m' = (m + 9) `mod` 12

-- | The arguments of @datetime@: the microsecond only when it is not zero.
civil :: Time -> [Integer]
civil t = [y, m, d, inDay `div` hour, inDay `div` (60 * second) `mod` 60, inDay `div` second `mod` 60] ++ [us | us /= 0]
  where
    (days, inDay) = t `divMod` day
    y = last (takeWhile (\n -> fromCivil (n, 1, 1) <= t) [1969 + days `div` (if days < 0 then 365 else 366) ..])
    m = last (takeWhile (\n -> fromCivil (y, n, 1) <= t) [1 .. 12])
    d = days - fromCivil (y, m, 1) `div` day + 1
    us = inDay `mod` second
