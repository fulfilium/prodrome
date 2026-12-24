{-# LANGUAGE NoFieldSelectors #-}
-- | SPEC §7: the syntax of FPL. Each constructor is a shape, and a language is
-- a list of shapes: its declaration is its literal form, field by field.
module Term
  ( Flat (..), Decay (..), Curve (..), CurvePoint (..), Conj (..), Offset (..), Gate (..)
  , Shift (..), Within (..), Importance (..), After (..), Recur (..), Periodic (..)
  , Piecewise (..), Piece (..), OffsetBy (..), Least (..), Mean (..), Member (..), Absent (..)
  , Ref (..), RefIn (..), Call (..), Argument (..), Unexpanded (..), Finding (..)
  , Unit (..), Delta (..), Exponent (..), Weight (..), Reach (..), Length (..), Label (..)
  , Digest (..), Rising (..), Start (..), Sharpness (..), Power (..), LeadUp (..)
  , TodoId (..), EventName (..), Segment (..)
  , Kernel, Closed, Term, Expanded, Tree (..), pattern Is, cata
  , closedOf, asTerm
  , term, smart, piecewise, leastOf, depth, deepest
  , hashOf, hashOfLiteral, parameter, own, layers, children
  , flat, absent, lastBy
  ) where

import Data.Bits (bit, shiftR)
import qualified Data.ByteString as B
import qualified Data.ByteString.Builder as Builder
import qualified Data.ByteString.Char8 as C
import qualified Data.ByteString.Lazy as L
import qualified Crypto.Hash.SHA256 as SHA256
import Data.Char (isHexDigit, isUpper)
import Data.Coerce (coerce)
import Data.Foldable (toList)
import Control.Monad ((>=>))
import Data.Functor.Foldable (cata, embed, hoist, project)
import Data.List (nub)
import Data.List.NonEmpty (NonEmpty (..))
import Data.Maybe (listToMaybe)
import Data.SOP (All)
import Data.String (IsString)
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import GHC.Generics (Generic)

import Form
import Literal
import Union

-- * The languages

-- | The shapes of a term that names nothing outside itself.
type Kernel =
  '[ Flat, Decay, Curve, Conj, Offset, Gate, Shift, Within, Importance, After
   , Recur, Periodic, Piecewise, OffsetBy, Least, Mean, Absent ]

-- | A term with a meaning (§7.2).
type Closed = Tree Kernel

-- | A term as a store holds it, with references and calls.
type Term = Tree (Call : Ref : RefIn : Kernel)

-- | A term after its calls (§7.5): one that did not expand leaves a finding.
type Expanded = Tree (Unexpanded : Ref : RefIn : Kernel)

-- | A term as a closed one, where it names nothing outside itself.
closedOf :: Functor f => Tree (f : Ref : RefIn : Kernel) -> Maybe Closed
closedOf = cata ((past >=> past >=> past) >=> fmap Tree . sequence)
  where
    past :: Union (f : fs) a -> Maybe (Union fs a)
    past = either (const Nothing) Just . split

-- | A closed term as one that a store can hold.
asTerm :: Closed -> Term
asTerm = hoist (wider . wider . wider)

-- * The shapes

data Flat a = Flat { value :: Unit }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Decay a = Decay
  { start :: Start, end :: Unit, endDate :: Time, leadUp :: LeadUp, startDate :: Maybe Time }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Curve a = Curve { points :: Rising NonEmpty CurvePoint }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data CurvePoint = CurvePoint { at :: Time, value :: Unit, label :: Label }
  deriving (Eq, Ord, Generic)
instance Written CurvePoint

data Conj a = Conj { terms :: [a], p :: Sharpness }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Offset a = Offset { delta :: Delta, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Gate a = Gate { gate, body :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Shift a = Shift { delta :: Reach, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Within a = Within { window :: Length, p :: Power, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Importance a = Importance { w :: Weight, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data After a = After { event :: EventName, anchor :: Time, term, pending :: a, needs :: Maybe Length }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Recur a = Recur { todo :: TodoId, anchor :: Time, term, pending :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Periodic a = Periodic { period :: Length, anchor :: Time, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Piecewise a = Piecewise { head :: a, pieces :: Rising [] (Piece a) }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Piece a = Piece { at :: Time, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)
instance Written a => Written (Piece a)

data OffsetBy a = OffsetBy { delta, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Least a = Least { terms :: NonEmpty a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Mean a = Mean { members :: NonEmpty (Member a), p :: Exponent }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Member a = Member { weight :: Weight, term :: a }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)
instance Written a => Written (Member a)

data Absent a = Absent
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Ref a = Ref { todo :: TodoId }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data RefIn a = RefIn { store :: TodoId, entity :: Segment }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Call a = Call { definition :: Digest, args :: [Argument a] }
  deriving (Eq, Ord, Generic, Functor, Foldable, Traversable)

data Unexpanded a = Unexpanded Finding
  deriving (Eq, Ord, Functor, Foldable, Traversable)

-- | What a call gives for a parameter.
data Argument a
  = ATerm a
  | ANumber Double
  | AnInstant Time
  | ASpan Span
  | AnEntity Text
  deriving (Eq, Ord, Show, Functor, Foldable, Traversable)

-- | Why a call did not expand (§7.5).
data Finding
  = Undefined Text
  | Unfit Text Why
  | TooLarge Text Integer
  | TooDeep Text
  deriving (Eq, Ord, Show)

-- * What a field holds

newtype Unit = Unit Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Unit where form = coerce (within 0 1 number)

-- | The level that a decay leaves.
newtype Start = Start Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Start where form = coerce (within 0 0.98 number)

newtype Delta = Delta Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Delta where form = coerce (within (-1) 1 number)

newtype Exponent = Exponent Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Exponent where form = coerce (within (-32) 0 number)

-- | The exponent of a 'Conj', which a literal can leave out.
newtype Sharpness = Sharpness Exponent deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Sharpness where { form = coerce (form @Exponent); asField name = optionalField (-4) name form id }

-- | The exponent of a 'Within'.
newtype Power = Power Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Power where form = coerce (within (-32) 32 number)

newtype Weight = Weight Double deriving newtype (Eq, Ord, Show, Num, Fractional, Real)
instance Written Weight where
  form = coerce (refine number \x -> if x > 0 then Nothing else Just "must be more than 0")

-- | A span that 64 bits of microseconds hold.
newtype Reach = Reach Span deriving newtype (Eq, Ord, Show, Num)
instance Written Reach where
  form = coerce (refine timespan \s ->
    if abs s < bit 63 then Nothing else Just "must fit in 64 bits of microseconds")

newtype Length = Length Span deriving newtype (Eq, Ord, Show, Num)
instance Written Length where
  form = coerce (refine (form @Reach) \s ->
    if s >= 1 then Nothing else Just ("must be at least " <> render (TimeDelta 1)))

-- | The length of a decay, which a literal can leave out.
newtype LeadUp = LeadUp Length deriving newtype (Eq, Ord, Show, Num)
instance Written LeadUp where { form = coerce (form @Length); asField name = optionalField (LeadUp (Length (7 * day))) name form id }

newtype TodoId = TodoId Text deriving newtype (Eq, Ord, Show, IsString)
instance Written TodoId where form = coerce todoId

-- | The name of what an 'After' waits for.
newtype EventName = EventName Text deriving newtype (Eq, Ord, Show, IsString)
instance Written EventName where
  form = coerce (refine text \s -> if T.null s then Just "must name an event" else Nothing)

-- | The name of an entity of another store.
newtype Segment = Segment Text deriving newtype (Eq, Ord, Show, IsString)
instance Written Segment where
  form = coerce (refine text \s ->
    if T.null s || T.any (== '/') s then Just "must be a text without /" else Nothing)

-- | A text that a literal can leave out where it is empty.
newtype Label = Label Text deriving newtype (Eq, Ord, Show, IsString)
instance Written Label where { form = coerce text; asField name = optionalField "" name form id }

newtype Digest = Digest Text deriving newtype (Eq, Ord, Show, IsString)
instance Written Digest where
  form = coerce (refine text \s ->
    if T.length s == 64 && T.all lowerHex s then Nothing else Just "must be 64 hex digits")
    where lowerHex c = isHexDigit c && not (isUpper c)

-- | A row that has an instant.
class Dated a where dated :: a -> Time
instance Dated CurvePoint where dated = (.at)
instance Dated (Piece a) where dated = (.at)

-- | Rows in the order of their instants, each later than the one before.
newtype Rising t a = Rising (t a)
  deriving stock (Functor, Foldable, Traversable)
  deriving newtype (Eq, Ord)
instance (Foldable t, Dated a, Written (t a)) => Written (Rising t a) where
  form = coerce (refine (form @(t a)) \rows -> let ts = dated <$> toList rows in
    if and (zipWith (<) ts (drop 1 ts)) then Nothing else Just "must have increasing instants")

instance Written a => Written (Argument a) where
  form = Form
    (\case
      ATerm a -> write form a
      ANumber x -> Float x
      AnInstant t -> DateTime t
      ASpan s -> TimeDelta s
      AnEntity s -> Str s)
    \place -> \case
      Float x -> Right (ANumber x)
      Int n -> Right (ANumber (fromInteger n))
      DateTime t -> Right (AnInstant t)
      TimeDelta s -> Right (ASpan s)
      Str s -> Right (AnEntity s)
      x -> ATerm <$> readAt form place x

-- * Terms

flat :: Flat :< fs => Unit -> Tree fs
flat = Term . Flat

absent :: Absent :< fs => Tree fs
absent = Term Absent

-- | The form of a term. Its parser builds each 'Piecewise' in normal form,
-- where that of 'Written' keeps it as the literal has it.
term :: forall fs. (All Functor fs, Piecewise :< fs, Eq (Tree fs), Written (Tree fs)) => Form (Tree fs)
term = Form (write form) \place x -> cata @(Tree fs) smart <$> readAt form place x

-- | A layer, with a 'Piecewise' in normal form.
smart :: (All Functor fs, Piecewise :< fs, Eq (Tree fs)) => Union fs (Tree fs) -> Tree fs
smart = \case
  Is (Piecewise h ps) -> piecewise h (toList ps)
  l -> embed l

-- | @mk_piecewise@: nested schedules are spliced, no two neighbours are equal,
-- and a schedule without a piece is its head.
piecewise :: (Piecewise :< fs, Eq (Tree fs)) => Tree fs -> [Piece (Tree fs)] -> Tree fs
piecewise h ps = case dedupe start later of
  [] -> start
  kept -> Term (Piecewise start (Rising kept))
  where
    (start, first) = open h
    ends = map (Just . (.at)) (drop 1 ps) ++ [Nothing]
    later = clip Nothing ((.at) <$> listToMaybe ps) first ++ concat (zipWith splice ps ends)
    splice (Piece at t) end = let (h', inside) = open t in
      Piece at (maybe h' (.term) (lastBy (.at) at inside)) : clip (Just at) end inside
    clip after until' = filter \q -> maybe True (< q.at) after && maybe True (> q.at) until'
    open = \case
      Term (Piecewise h' (Rising ps')) -> (h', ps')
      t -> (t, [])
    dedupe _ [] = []
    dedupe previous (q : qs)
      | q.term == previous = dedupe previous qs
      | otherwise = q : dedupe q.term qs

-- | The least of several demands: one alone is itself, and none is absent.
leastOf :: (Least :< fs, Absent :< fs, Eq (Tree fs)) => [Tree fs] -> Tree fs
leastOf several = case nub several of
  [] -> absent
  [one] -> one
  t : ts -> Term (Least (t :| ts))

-- | The last of some rows, in the order of their instants, at or before an
-- instant.
lastBy :: (a -> Time) -> Time -> [a] -> Maybe a
lastBy instantOf now = foldl (\found x -> if instantOf x <= now then Just x else found) Nothing

-- | The depth of a layer is one more than that of its deepest child. A
-- schedule has the depth of its deepest piece.
depth :: (Piecewise :< fs, All Functor fs, All Foldable fs) => Tree fs -> Int
depth = cata \case
  Is (Piecewise h ps) -> maximum (h : map (.term) (toList ps))
  l -> if null l then 0 else 1 + maximum l

deepest :: Int
deepest = 192

-- * The hash (SPEC §7.4)

-- | The children of a layer, in the order of their fields.
children :: (All Functor fs, All Foldable fs) => Tree fs -> [Tree fs]
children = toList . project

hashOf :: Term -> Text
hashOf = hashOfLiteral . write form

-- | The hash of the literal of a term or of a body.
hashOfLiteral :: Literal -> Text
hashOfLiteral = snd . last . layers

-- | Each layer of the literal of a term or of a body, children first: its own
-- bytes and its hash. The print has the fields in declared order, and the tag
-- of a field follows from the kind of its literal.
layers :: Literal -> [(B.ByteString, Text)]
layers literal = concat below ++ [(mine, name)]
  where
    (mine, kids) = own literal
    below = map layers kids
    name = hexText (SHA256.hash (B.concat ("memo " : C.pack (show (B.length mine)) : ":" : mine : [" " <> encodeUtf8 (snd (last k)) | k <- below])))
    hexText = T.pack . concatMap (\b -> let s = hex b in if length s < 2 then '0' : s else s) . B.unpack

-- | The index and the sort of a parameter of a body (SPEC §7.5).
parameter :: Literal -> Maybe (Int, Text)
parameter = \case
  Apply "Arg" [(Just "index", Int i), (Just "sort", Str s)] -> Just (fromInteger i, s)
  _ -> Nothing

-- | The own bytes of the outermost layer, and the children it names. It reads
-- the literal and not the form of each field: a body has holes in place of
-- numbers and instants, and no form of a field reads a hole.
own :: Literal -> (B.ByteString, [Literal])
own literal = case literal of
  _ | Just p <- parameter literal -> (nameBytes "Arg" <> sorted p, [])
  Apply constructor args' -> let parts = map keyed args' in (nameBytes constructor <> foldMap fst parts, concatMap snd parts)
  scalar -> tagged "" scalar
  where
    keyed (key, x) = let name = maybe "" id key; (bytes, kids) = tagged name x in (nameBytes name <> bytes, kids)
    tagged name x = case x of
      Tuple xs | Just constructor <- lookup name [("points", "CurvePoint"), ("pieces", "Piece"), ("members", "Member")] ->
        let rows = [map keyed fields | Apply _ fields <- xs]
         in ("W" <> nameBytes constructor <> count (length xs) <> foldMap (foldMap fst) rows, concatMap (concatMap snd) rows)
      Tuple xs | name == "args" -> let parts = map (tagged "") xs in ("L" <> count (length xs) <> foldMap fst parts, concatMap snd parts)
      Tuple xs -> ("L" <> count (length xs), xs)
      Str s | name == "definition" -> ("H" <> B.pack (bytesOfHex (T.unpack s)), [])
            | otherwise -> let bytes = encodeUtf8 s in ("T" <> count (B.length bytes) <> bytes, [])
      Float r -> ("R" <> build (Builder.doubleBE (if r == 0 then 0 else r)), [])
      Int n -> tagged name (Float (fromInteger n))
      DateTime t -> ("I" <> wide (1000 * (t - fromCivil (1, 1, 1))), [])
      TimeDelta s -> ("S" <> wide (1000 * s), [])
      None -> ("N", [])
      -- No field of a term holds a truth value, so SPEC §7.4 gives it no bytes.
      Bool _ -> ("", [])
      Apply _ _ | Just p <- parameter x, snd p /= "term" -> (sorted p, [])
                | otherwise -> ("C", [x])
    sorted (i, s) = "A" <> build (Builder.word16BE (fromIntegral i)) <> encodeUtf8 (T.take 1 s)
    nameBytes s = build (Builder.word8 (fromIntegral (T.length s))) <> encodeUtf8 s
    count n = build (Builder.word64BE (fromIntegral n))
    wide n = B.pack [fromInteger (n `shiftR` (8 * k)) | k <- [15, 14 .. 0]]
    build = L.toStrict . Builder.toLazyByteString
    bytesOfHex (a : b : rest) = read ("0x" ++ [a, b]) : bytesOfHex rest
    bytesOfHex _ = []
