-- | SPEC §2: how a type of values is written as literals.
--
-- A 'Form' is a printer and a parser of one type. A constructor is written
-- once, as the list of its fields, and the print and the parse both come from
-- that list. So @parse form (print form x) == Right x@ for each form here.
module Form
  ( Form (..), printed, parsed, refine
  , Fields, field, fieldOr, optionalField, leftOut, suchThat, variants, sumOf, only, canonical
  , boolean, integer, real, number, within, text, identifier, todoId, actorName, instant, timespan, tupleOf, orNone
  ) where

import Control.Monad (ap, liftM, unless)
import Data.Char (isAsciiLower, isAsciiUpper, isDigit)
import Data.List (find)
import Data.Text (Text)
import qualified Data.Text as T

import Literal

-- | The parser takes the name of the place, for the sentence of a refusal.
data Form a = Form { write :: a -> Literal, readAt :: Text -> Literal -> Either Why a }

printed :: Form a -> a -> Text
printed form = render . write form

parsed :: Form a -> Text -> Either Why a
parsed form source = parse source >>= readAt form ""

-- | The values of a form that keep a rule. The rule gives the end of the
-- sentence that refuses, after the name of the place.
refine :: Form a -> (a -> Maybe Why) -> Form a
refine form rule = Form (write form) $ \place x -> do
  a <- readAt form place x
  maybe (Right a) (\why -> Left (T.unwords [place, why])) (rule a)

-- | The fields of a constructor of @r@, which together give an @a@. The
-- printer gives each field of an @r@, and the parser takes the named
-- arguments and leaves those that it does not read.
data Fields r a = Fields [Text] (r -> [(Text, Literal)]) (Reader a)

newtype Reader a = Reader { runReader :: (Text, [(Text, Literal)]) -> Either Why (a, [(Text, Literal)]) }

instance Functor Reader where fmap = liftM
instance Applicative Reader where { pure a = Reader (\(_, args) -> Right (a, args)); (<*>) = ap }
instance Monad Reader where
  Reader m >>= f = Reader (\(name, args) -> m (name, args) >>= \(a, rest) -> runReader (f a) (name, rest))

instance Functor (Fields r) where fmap f (Fields names out into) = Fields names out (fmap f into)
instance Applicative (Fields r) where
  pure a = Fields [] (const []) (pure a)
  Fields ns out f <*> Fields ns' out' a = Fields (ns ++ ns') (\r -> out r ++ out' r) (f <*> a)

-- | One field: its name, its form, and its value in the whole.
field :: Text -> Form a -> (r -> a) -> Fields r a
field name form get = fieldElse name (\place -> Left (place <> " is missing")) form get

-- | A field with a default: a literal can leave it out. The print always has it.
fieldOr :: a -> Text -> Form a -> (r -> a) -> Fields r a
fieldOr value name = fieldElse name (const (Right value))

-- | A field of a term with a default: a literal can leave it out, or write
-- @None@ in its place. The print always has it.
optionalField :: a -> Text -> Form a -> (r -> a) -> Fields r a
optionalField value name form = fieldOr value name $ Form (write form) $ \place -> \case
  None -> Right value
  x -> readAt form place x

-- | A field that the print leaves out where it has no value.
leftOut :: Text -> Form a -> (r -> Maybe a) -> Fields r (Maybe a)
leftOut name form get = Fields names (\r -> [(name, write form a) | Just a <- [get r]]) into
  where Fields names _ into = optionalField Nothing name (Form (const None) (\place x -> Just <$> readAt form place x)) get

fieldElse :: Text -> (Text -> Either Why a) -> Form a -> (r -> a) -> Fields r a
fieldElse name absent form get = Fields [name] (\r -> [(name, write form (get r))]) $ Reader $ \(constructor, args) ->
  let place = constructor <> "." <> name
      (before, rest) = break ((== name) . fst) args
   in case rest of
        (_, x) : after -> (\a -> (a, before ++ after)) <$> readAt form place x
        [] -> (\a -> (a, args)) <$> absent place

-- | Refuse a value that breaks a rule. The rule gives the sentence.
infixl 3 `suchThat`

suchThat :: Fields r a -> (a -> Maybe Why) -> Fields r a
suchThat (Fields names out (Reader into)) rule = Fields names out $ Reader $ \input -> do
  (a, rest) <- into input
  maybe (Right (a, rest)) Left (rule a)

-- | A sum type. The name of a constructor in a literal is its name in Haskell,
-- which is the first word that 'show' gives.
variants :: Show r => [(Text, Fields r r)] -> Form r
variants = sumOf (T.pack . takeWhile (`notElem` (" {" :: String)) . show)

-- | A type of one constructor, under a name.
only :: Text -> Fields r r -> Form r
only name fields = sumOf (const name) [(name, fields)]

-- | A sum type, with the name of the constructor of each value.
sumOf :: (r -> Text) -> [(Text, Fields r r)] -> Form r
sumOf nameOf table = Form out into
  where
    out r = case find ((== nameOf r) . fst) table of
      Just (name, Fields _ values _) -> Apply name [(Just key, x) | (key, x) <- values r]
      Nothing -> error ("a constructor without a form: " ++ T.unpack (nameOf r))
    into place literal = case literal of
      Apply name args | Just (Fields names _ (Reader reader)) <- lookup name table -> do
        (r, rest) <- align name names args >>= \named -> reader (name, named)
        unless (null rest) (Left (name <> " has no field " <> fst (head rest)))
        Right r
      Apply name _ | T.null place -> Left ("unknown constructor " <> T.concat ["\"", name, "\""])
      _ -> Left (T.concat (["a " <> place <> " cannot be " | not (T.null place)] ++ [T.take 40 (render literal)]))
    -- Positional arguments take the first fields, in declared order.
    align name names args
      | length positional > length names = Left (name <> " takes " <> T.pack (show (length names)) <> " fields")
      | otherwise = Right (zip names (map snd positional) ++ [(key, x) | (Just key, x) <- keyed])
      where (positional, keyed) = span ((== Nothing) . fst) args

-- | The literals of a form, each in its canonical spelling.
canonical :: Form a -> Form Literal
canonical form = Form id (\place x -> write form <$> readAt form place x)

-- * The forms of the plain values

plain :: Text -> (a -> Literal) -> (Literal -> Maybe a) -> Form a
plain kind out into = Form out $ \place x -> maybe (Left (T.concat [place, " must be ", kind, ", got ", T.take 40 (render x)])) Right (into x)

boolean :: Form Bool
boolean = plain "True or False" Bool (\case Bool b -> Just b; _ -> Nothing)

integer :: Form Integer
integer = plain "an integer" Int (\case Int n -> Just n; _ -> Nothing)

-- | A finite float.
real :: Form Double
real = plain "a float" Float (\case Float x -> Just x; _ -> Nothing)

-- | A float field of a term, which reads an integer too.
number :: Form Double
number = plain "a number" Float (\case Float x -> Just x; Int n -> Just (fromInteger n); _ -> Nothing)

-- | The numbers of a form from @low@ to @high@.
within :: Double -> Double -> Form Double -> Form Double
within low high form = refine form $ \value -> if low <= value && value <= high then Nothing else
  Just (T.concat ["must be in [", brief low, ", ", brief high, "], got ", brief value])
  where brief x = let s = T.pack (renderFloat x) in maybe s id (T.stripSuffix ".0" s)

text :: Form Text
text = plain "a text" Str (\case Str s -> Just s; _ -> Nothing)

-- | The id of a todo, and the name of an actor (§4).
identifier, todoId, actorName :: Form Text
identifier = refine text $ \s -> if maybe False (isAsciiAlpha . fst) (T.uncons s) && T.all (\c -> isAsciiAlpha c || isDigit c || c == '_') s then Nothing else
  Just "must be a letter of A-Z or a-z, and then any of A-Z, a-z, 0-9 and _"
todoId = refine text $ \s -> if not (T.null s) && T.all idLetter s then Nothing else Just "must be one or more of a-z, 0-9, _ and -"
actorName = refine text $ \s -> if maybe False (isAsciiLower . fst) (T.uncons s) && T.all idLetter s then Nothing else
  Just "must be a letter of a-z, and then any of a-z, 0-9, _ and -"

isAsciiAlpha, idLetter :: Char -> Bool
isAsciiAlpha c = isAsciiLower c || isAsciiUpper c
idLetter c = isAsciiLower c || isDigit c || c == '_' || c == '-'

instant :: Form Time
instant = plain "an instant" DateTime (\case DateTime t -> Just t; _ -> Nothing)

timespan :: Form Span
timespan = plain "a span" TimeDelta (\case TimeDelta s -> Just s; _ -> Nothing)

tupleOf :: Form a -> Form [a]
tupleOf form = Form (Tuple . map (write form)) $ \place -> \case
  Tuple xs -> traverse (readAt form place) xs
  x -> Left (T.concat [place, " must be a tuple, got ", T.take 40 (render x)])

orNone :: Form a -> Form (Maybe a)
orNone form = Form (maybe None (write form)) $ \place -> \case
  None -> Right Nothing
  x -> Just <$> readAt form place x
