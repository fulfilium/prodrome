-- | SPEC §2: how a type of values is written as literals.
--
-- A 'Form' is a printer and a parser of one type. A constructor is written
-- once, as the list of its fields, and the print and the parse both come from
-- that list. So @parse form (print form x) == Right x@ for each form here.
--
-- The declaration of a record is such a list already: 'Written' reads the form
-- of a type off its declaration, with the form of each field from its type.
module Form
  ( Form (..), printed, parsed, refine
  , Fields, field, fieldOr, optionalField, leftOut, suchThat, variants, sumOf, only, canonical
  , boolean, integer, real, number, within, text, identifier, todoId, actorName, instant, timespan, tupleOf, orNone
  , Written (..), Variants (..), Arguments, named, snake
  ) where

import Control.Monad (ap, liftM)
import Data.Char (isAsciiLower, isAsciiUpper, isDigit, isUpper, toLower)
import Data.List (find)
import Data.List.NonEmpty (NonEmpty, nonEmpty)
import Data.Foldable (toList)
import Data.SOP
import Data.Text (Text)
import qualified Data.Text as T
import qualified GHC.Generics as GHC
import Generics.SOP (ConstructorInfo (..), FieldInfo (..), constructorInfo, constructorName)
import Generics.SOP.GGP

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
sumOf nameOf table = named out [(name, runFields fields) | (name, fields) <- table]
  where
    out r = case find ((== nameOf r) . fst) table of
      Just (name, Fields _ values _) -> Apply name [(Just key, x) | (key, x) <- values r]
      Nothing -> error ("a constructor without a form: " ++ T.unpack (nameOf r))

type Arguments = [(Maybe Text, Literal)]

-- | The parser of a constructor, from its name and its arguments.
runFields :: Fields r a -> Text -> Arguments -> Either Why a
runFields (Fields names _ (Reader reader)) name args = do
  (a, rest) <- align args >>= \given -> reader (name, given)
  mapM_ (\(key, _) -> Left (name <> " has no field " <> key)) (take 1 rest)
  Right a
  where
    -- Positional arguments take the first fields, in declared order.
    align args
      | length positional > length names = Left (name <> " takes " <> T.pack (show (length names)) <> " fields")
      | otherwise = Right (zip names (map snd positional) ++ [(key, x) | (Just key, x) <- keyed])
      where (positional, keyed) = span ((== Nothing) . fst) args

-- | A sum type, from its printer and the parser of each constructor.
named :: (r -> Literal) -> [(Text, Text -> Arguments -> Either Why r)] -> Form r
named out parsers = Form out \place -> \case
  Apply name args | Just parser <- lookup name parsers -> parser name args
  Apply name _ | T.null place -> Left ("unknown constructor " <> T.concat ["\"", name, "\""])
  literal -> Left (T.concat (["a " <> place <> " cannot be " | not (T.null place)] ++ [T.take 40 (render literal)]))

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

-- * The form that a declaration has

-- | A type with one form. That of a record or of a sum is its declaration:
-- the constructors, and in each the names and the types of the fields.
class Written a where
  form :: Form a
  default form :: Variants a => Form a
  form = named out parsers

  -- | The value of a field of this type that a literal leaves out.
  omitted :: Maybe a
  omitted = Nothing

-- | A sum, open: the printer, and the parser of each constructor.
class Variants r where
  out :: r -> Literal
  parsers :: [(Text, Text -> Arguments -> Either Why r)]

instance {-# OVERLAPPABLE #-} (GHC.Generic r, GFrom r, GTo r, GDatatypeInfo r, All2 Written (GCode r)) => Variants r where
  out = hcollapse . hczipWith (Proxy @(All Written)) (\given -> K . print' given) (infoOf @r) . unSOP . gfrom
    where print' given r = let Fields _ values _ = declared given in Apply (T.pack (constructorName given)) [(Just key, x) | (key, x) <- values r]
  parsers = hcollapse (hczipWith (Proxy @(All Written)) (\given (Fn put) -> K (parser given (gto . SOP . unK . put))) (infoOf @r) injections)
    where parser given whole = (T.pack (constructorName given), runFields (whole <$> declared given))

infoOf :: forall r. GDatatypeInfo r => NP ConstructorInfo (GCode r)
infoOf = constructorInfo (gdatatypeInfo (Proxy @r))

-- | The fields of a constructor, each with the form of its type. A name such
-- as @endDate@ is written @end_date@.
declared :: All Written xs => ConstructorInfo xs -> Fields (NP I xs) (NP I xs)
declared given = hsequence (hczipWith (Proxy @Written) (\(K key) (Fn get) -> one key (unI . get . K)) names projections)
  where
    one key = maybe (field name) (`optionalField` name) omitted form
      where name = snake (T.pack key)
    names = case given of
      Record _ fields -> hmap (\(FieldInfo key) -> K key) fields
      _ -> hpure (K "")

-- | The name of a field in a literal, from its name in Haskell.
snake :: Text -> Text
snake = T.concatMap \c -> T.pack (if isUpper c then ['_', toLower c] else [c])

-- * The forms of the plain types

-- | A literal is a form of itself, so a shape can hold literals (§7.5).
instance Written Literal where form = Form id (const Right)
instance Written Bool where form = boolean
instance Written Double where form = real
instance Written Text where form = text
instance Written Time where form = instant
instance Written a => Written [a] where form = tupleOf form
instance Written a => Written (Maybe a) where { form = orNone form; omitted = Just Nothing }

-- | The sentence of an empty one names its constructor, and not its field.
instance Written a => Written (NonEmpty a) where
  form = Form (write form . toList) \place x -> readAt form place x
    >>= maybe (Left (T.takeWhile (/= '.') place <> " needs a member")) Right . nonEmpty
