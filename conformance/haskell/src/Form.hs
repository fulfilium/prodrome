-- | SPEC §2: how a type of values is written as literals.
--
-- A 'Form' is a printer and a parser of one type. A constructor is written
-- once, as the list of its fields, and the print and the parse both come from
-- that list. So @parse form (print form x) == Right x@ for each form here.
--
-- The declaration of a record is such a list already: 'Written' reads the form
-- of a type off its declaration, with the form of each field from its type.
module Form
  ( Form (..), printed, parsed, refine, must, mustBe
  , Fields (..), tag, from, field, fieldOr, optionalField, suchThat, anyOf, oneOf, variants, only, canonical
  , boolean, integer, real, number, within, text, identifier, isIdentifier, todoId, actorName
  , instant, timespan, tupleOf, orNone
  , Written (..), Variants (..), fromDeclaration, oneWord, snake
  , OrNone (..), OrEmpty (..), OrBlank (..), LeftOut (..), Count (..)
  ) where

import Control.Monad.Trans.Class (lift)
import Control.Monad.Trans.Reader (ReaderT (..))
import Control.Monad.Trans.State.Strict (StateT (..))
import Data.Coerce (coerce)
import Data.Char (isAsciiLower, isAsciiUpper, isDigit, isUpper, toLower)
import Data.List.NonEmpty (NonEmpty, nonEmpty)
import Data.Foldable (toList)
import Data.Functor.Compose (Compose (..))
import Data.SOP hiding (Compose)
import Data.String (IsString)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import qualified GHC.Generics as GHC
import Generics.SOP (ConstructorInfo (..), FieldInfo (..), constructorInfo, constructorName)
import Generics.SOP.GGP

import Flow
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

-- | The values of a form for which a test holds. @number & must "be more than
-- 0" (> 0)@ reads the numbers above 0, and refuses each other with these words.
must :: Why -> (a -> Bool) -> Form a -> Form a
must rule holds form = refine form \a -> if holds a then Nothing else Just ("must " <> rule)

-- | The refusal of a literal of the wrong kind.
mustBe :: Text -> Text -> Literal -> Either Why a
mustBe place kind x = Left (T.concat [place, " must be ", kind, ", got ", T.take 40 (render x)])

-- | The fields of a value of @r@, which together give an @a@: what they write
-- of an @r@, and for each constructor that they can have, how to read them.
--
-- A constructor is its name and then its fields, one after the other. Where one
-- of these is itself a sum, the whole has a constructor for each of its own.
data Fields r a = Fields (r -> (Text, [(Text, Literal)])) [(Text, Arguments a)]

-- | A reader of named arguments, which knows the names that it takes. It has
-- the name of the constructor, for the sentences, and leaves what it does not
-- take.
type Arguments = Compose ((,) [Text]) (ReaderT Text (StateT [(Text, Literal)] (Either Why)))

instance Functor (Fields r) where fmap f (Fields out into) = Fields out (fmap f <$$> into)
instance Applicative (Fields r) where
  pure a = Fields mempty [("", pure a)]
  Fields out f <*> Fields out' a =
    Fields (out <> out') [(name <> name', g <*> x) | (name, g) <- f, (name', x) <- a]

(<$$>) :: (Functor f, Functor g) => (a -> b) -> f (g a) -> f (g b)
(<$$>) = fmap . fmap

-- | The name of a constructor.
tag :: Text -> Fields r ()
tag name = Fields (const (name, [])) [(name, pure ())]

-- | The fields of a part, as fields of the whole.
from :: (r -> s) -> Fields s a -> Fields r a
from part (Fields out into) = Fields (out . part) into

-- | One field: its name, its form, and its value in the whole.
field :: Text -> Form a -> (r -> a) -> Fields r a
field name = fieldElse name \place -> Left (place <> " is missing")

-- | A field with a default: a literal can leave it out. The print always has it.
fieldOr :: a -> Text -> Form a -> (r -> a) -> Fields r a
fieldOr value name = fieldElse name (const (Right value))

-- | A field of a term with a default: a literal can leave it out, or write
-- @None@ in its place. The print always has it.
optionalField :: a -> Text -> Form a -> (r -> a) -> Fields r a
optionalField value name form = fieldOr value name $ Form (write form) \place -> \case
  None -> Right value
  x -> readAt form place x

fieldElse :: Text -> (Text -> Either Why a) -> Form a -> (r -> a) -> Fields r a
fieldElse name absent form get = Fields (\r -> ("", [(name, write form (get r))])) [("", taken)]
  where
    taken = Compose ([name], ReaderT \constructor -> StateT \args ->
      let place = constructor <> "." <> name in case break ((== name) . fst) args of
        (before, (_, x) : after) -> (, before ++ after) <$> readAt form place x
        _ -> (, args) <$> absent place)

-- | Refuse a value that breaks a rule. The rule gives the sentence.
infixl 3 `suchThat`

suchThat :: Fields r a -> (a -> Maybe Why) -> Fields r a
suchThat (Fields out into) rule = Fields out (kept <$$> into)
  where
    kept (Compose (names, reader)) = Compose (names, reader >>= checked)
    checked a = maybe (pure a) (lift . lift . Left) (rule a)

-- | The form of a value from its constructors.
anyOf :: Fields r r -> Form r
anyOf fields@(Fields out _) = oneOf (written . out) [fields]
  where written (name, args) = Apply name [(Just key, x) | (key, x) <- args]

-- | A sum type, from its printer and the constructors that a literal can have.
oneOf :: (r -> Literal) -> [Fields q r] -> Form r
oneOf out constructors = Form out \place -> \case
  Apply name args | Just arguments <- lookup name table -> runArguments arguments name args
  Apply name _ | T.null place -> Left ("unknown constructor " <> T.concat ["\"", name, "\""])
  literal | T.null place -> Left (start literal)
          | otherwise -> Left (T.concat ["a ", place, " cannot be ", start literal])
  where
    table = concat [into | Fields _ into <- constructors]
    start = T.take 40 . render

-- | A type of one constructor, under a name.
only :: Text -> Fields r r -> Form r
only name fields = anyOf (tag name *> fields)

-- | A sum type. The name of a constructor in a literal is its name in Haskell,
-- which is the first word that 'show' gives.
variants :: Show r => [(Text, Fields r r)] -> Form r
variants table = oneOf (\r -> write (formOf (constructorOf r)) r) [tag name *> fields | (name, fields) <- table]
  where
    constructorOf = T.pack . takeWhile (`notElem` (" {" :: String)) . show
    formOf name = maybe (error ("a constructor without a form: " ++ T.unpack name)) (only name) (lookup name table)

runArguments :: Arguments a -> Text -> [(Maybe Text, Literal)] -> Either Why a
runArguments (Compose (names, reader)) name args = do
  (a, rest) <- align >>= runStateT (runReaderT reader name)
  mapM_ (\(key, _) -> Left (name <> " has no field " <> key)) (take 1 rest)
  Right a
  where
    -- Positional arguments take the first fields, in declared order.
    align
      | length positional > length names =
          Left (T.concat [name, " takes ", T.pack (show (length names)), " fields"])
      | otherwise = Right (zip names (map snd positional) ++ [(key, x) | (Just key, x) <- keyed])
    (positional, keyed) = span ((== Nothing) . fst) args

-- | The literals of a form, each in its canonical spelling.
canonical :: Form a -> Form Literal
canonical form = Form id (\place x -> write form <$> readAt form place x)

-- * The forms of the plain values

plain :: Text -> (a -> Literal) -> (Literal -> Maybe a) -> Form a
plain kind out into = Form out \place x -> maybe (mustBe place kind x) Right (into x)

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
within low high form = refine form \value ->
  if low <= value && value <= high then Nothing
  else Just (T.concat ["must be in [", brief low, ", ", brief high, "], got ", brief value])
  where brief x = let s = T.pack (renderFloat x) in maybe s id (T.stripSuffix ".0" s)

text :: Form Text
text = plain "a text" Str (\case Str s -> Just s; _ -> Nothing)

-- | The id of a todo, and the name of an actor (§4).
identifier, todoId, actorName :: Form Text
identifier = text & must "be a letter of A-Z or a-z, and then any of A-Z, a-z, 0-9 and _" isIdentifier
todoId = text & must "be one or more of a-z, 0-9, _ and -" (spelled idLetter idLetter)
actorName = text & must "be a letter of a-z, and then any of a-z, 0-9, _ and -" (spelled isAsciiLower idLetter)

isIdentifier :: Text -> Bool
isIdentifier = spelled isAsciiAlpha \c -> isAsciiAlpha c || isDigit c || c == '_'

-- | A text whose first letter is one of the first set, and each other one of
-- the second.
spelled :: (Char -> Bool) -> (Char -> Bool) -> Text -> Bool
spelled first other s = case T.uncons s of
  Just (c, rest) -> first c && T.all other rest
  Nothing -> False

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
  x -> mustBe place "a tuple" x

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
  form = anyOf cases

  -- | A field of this type, under a name.
  asField :: Text -> Fields a a
  asField name = field name form id

-- | The constructors of a type, each with its fields.
class Variants r where
  cases :: Fields r r

instance {-# OVERLAPPABLE #-} Declared r => Variants r where cases = fromDeclaration

type Declared r = (GHC.Generic r, GFrom r, GTo r, GDatatypeInfo r, All2 Written (GCode r))

-- | The constructors that a declaration has.
fromDeclaration :: forall r. Declared r => Fields r r
fromDeclaration = Fields
  (hcollapse . hczipWith (Proxy @(All Written)) written infos . unSOP . gfrom)
  (concat (hcollapse (hczipWith (Proxy @(All Written)) parsers infos injections)))
  where
    infos = constructorInfo (gdatatypeInfo (Proxy @r))

    written :: All Written xs => ConstructorInfo xs -> NP I xs -> K (Text, [(Text, Literal)]) xs
    written given = let Fields out _ = constructor given in K . out

    parsers :: All Written xs
      => ConstructorInfo xs -> Injection (NP I) (GCode r) xs -> K [(Text, Arguments r)] xs
    parsers given (Fn put) = K (fmap (gto . SOP . unK . put) <$$> into)
      where Fields _ into = constructor given

-- | One constructor. A name such as @endDate@ is written @end_date@.
constructor :: forall xs. All Written xs => ConstructorInfo xs -> Fields (NP I xs) (NP I xs)
constructor given = tag (literalName (constructorName given)) *>
  hsequence (hczipWith (Proxy @Written) fieldAt names projections)
  where
    fieldAt :: Written x => K Text x -> Projection I xs x -> Fields (NP I xs) x
    fieldAt (K key) (Fn get) = from (unI . get . K) (asField key)
    names = case given of
      Record _ fields -> hmap (\(FieldInfo key) -> K (snake (literalName key))) fields
      _ -> hpure (K "")

-- | The name in a literal, from the name in Haskell. A prime at the end keeps
-- two names of Haskell apart, and a literal has none.
literalName :: String -> Text
literalName = T.dropWhileEnd (== '\'') . T.pack

snake :: Text -> Text
snake = T.dropWhile (== '_') . T.concatMap \c -> T.pack (if isUpper c then ['_', toLower c] else [c])

-- | The form of a type whose constructors are words: @InForce@ is written
-- @'in_force'@.
oneWord :: (Show a, Eq a, Bounded a, Enum a) => Form a
oneWord = Form (Str . word) \place -> \case
  Str s | Just a <- lookup s [(word a, a) | a <- every] -> Right a
  _ -> Left (place <> " must be one of " <> T.intercalate ", " (map word every))
  where
    every = [minBound .. maxBound]
    word = snake . literalName . show

-- * The forms of the plain types

-- | A literal is a form of itself, so a shape can hold literals (§7.5).
instance Written Literal where form = Form id (const Right)
instance Written Bool where form = boolean
instance Written Text where form = text
instance Written Time where form = instant
instance Written Double where form = number
instance Written a => Written [a] where form = tupleOf form
instance Written a => Written (Maybe a) where
  form = orNone form
  asField name = fieldOr Nothing name form id

-- | A whole number that is no instant.
newtype Count = Count { count :: Integer }
  deriving newtype (Eq, Ord, Show, Enum, Num, Real, Integral)
instance Written Count where form = coerce integer

-- | A value or @None@, which a literal always states.
newtype OrNone a = OrNone (Maybe a)
  deriving stock (Functor, Foldable, Traversable)
  deriving newtype (Eq, Ord, Show)
instance Written a => Written (OrNone a) where form = coerce (form @(Maybe a))

-- | A map from the ids of todos, as its pairs in the order of the ids.
instance Written a => Written (Map Text a) where
  form = Form (write (tupleOf pair) . M.toAscList) \place x -> M.fromDistinctAscList <$> readAt sorted place x
    where
      sorted = tupleOf pair
        & must "be sorted by situation, with each situation once" (map fst &. \ids -> distinct ids == ids)
      pair = Form (\(s, a) -> Tuple [Str s, write form a]) \place -> \case
        Tuple [s, x] -> (,) <$> readAt todoId place s <*> readAt form place x
        _ -> Left (place <> " must hold pairs of a situation and a move")

-- | A value that a literal can leave out, and is then empty.
newtype OrEmpty a = OrEmpty { given :: a } deriving newtype (Eq, Ord, Show, Semigroup, Monoid, IsString)
instance (Monoid a, Written a) => Written (OrEmpty a) where
  form = coerce (form @a)
  asField name = fieldOr (OrEmpty mempty) name form id

-- | A value that a literal can leave out, and @''@ where there is none.
newtype OrBlank a = OrBlank (Maybe a) deriving newtype (Eq, Ord, Show)
instance Written a => Written (OrBlank a) where
  form = Form (\(OrBlank a) -> maybe (Str "") (write form) a) \place -> \case
    Str "" -> Right (OrBlank Nothing)
    x -> OrBlank . Just <$> readAt form place x
  asField name = fieldOr (OrBlank Nothing) name form id

-- | A value that the print leaves out where there is none.
newtype LeftOut a = LeftOut (Maybe a) deriving newtype (Eq, Ord, Show)
instance Written a => Written (LeftOut a) where
  form = coerce (form @(Maybe a))
  asField name = Fields (\(LeftOut a) -> ("", [(name, write form x) | Just x <- [a]])) into
    where Fields _ into = fieldOr (LeftOut Nothing) name form id

-- | The sentence of an empty one names its constructor, and not its field.
instance Written a => Written (NonEmpty a) where
  form = Form (write form . toList) \place x -> readAt form place x
    >>= maybe (Left (T.takeWhile (/= '.') place <> " needs a member")) Right . nonEmpty
