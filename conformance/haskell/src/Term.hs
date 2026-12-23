{-# LANGUAGE DeriveTraversable #-}
-- | SPEC §7: the syntax of FPL, its normal form, and its hash (§7.4).
module Term
  ( TermF (..), Term (..), CurvePoint (..), Piece (..), Member (..), Argument (..), Finding (..)
  , cata, layerOf, term, termAsStored, piecewise, leastOf, normalize, depth, deepest
  , hashOf, hashOfLiteral, own, layers, children, findingsIn
  , flat, absent
  ) where

import qualified Data.ByteString as B
import qualified Data.ByteString.Builder as Builder
import qualified Data.ByteString.Lazy as L
import qualified Data.ByteString.Char8 as C
import qualified Crypto.Hash.SHA256 as SHA256
import Data.Foldable (toList)
import Data.List (nub, sort)
import Data.Bits (bit, shiftR)
import Data.Char (isHexDigit, isUpper)
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)

import Form
import Literal

-- | One layer of a term. 'Leaf' is the layer that stands for a call that did
-- not expand (§7.5). No literal holds it.
data TermF a
  = Flat { value :: Double }
  | Decay { start, end :: Double, endDate :: Time, leadUp :: Span, startDate :: Maybe Time }
  | Curve { points :: [CurvePoint] }
  | Conj { terms :: [a], p :: Double }
  | Offset { shift :: Double, inner :: a }
  | Gate { gate, body :: a }
  | Shift { delta :: Span, inner :: a }
  | Within { window :: Span, p :: Double, inner :: a }
  | Importance { w :: Double, inner :: a }
  | After { event :: Text, anchor :: Time, inner, pending :: a, needs :: Maybe Span }
  | Recur { todo :: Text, anchor :: Time, inner, pending :: a }
  | Periodic { period :: Span, anchor :: Time, inner :: a }
  | Piecewise { before :: a, pieces :: [Piece a] }
  | OffsetBy { by, inner :: a }
  | Least { terms :: [a] }
  | Mean { members :: [Member a], p :: Double }
  | Ref { todo :: Text }
  | RefIn { store, todo :: Text }
  | Absent
  | Call { definition :: Text, args :: [Argument a] }
  | Leaf Finding
  deriving (Eq, Ord, Show, Functor, Foldable, Traversable)

data CurvePoint = CurvePoint { pointAt :: Time, pointValue :: Double, label :: Text }
  deriving (Eq, Ord, Show)

data Piece a = Piece { from :: Time, piece :: a }
  deriving (Eq, Ord, Show, Functor, Foldable, Traversable)

data Member a = Member { weight :: Double, member :: a }
  deriving (Eq, Ord, Show, Functor, Foldable, Traversable)

data Argument a = ATerm a | ANumber Double | AnInstant Time | ASpan Span | AnEntity Text
  deriving (Eq, Ord, Show, Functor, Foldable, Traversable)

-- | Why a call did not expand (§7.5).
data Finding = Undefined Text | Unfit Text Why | TooLarge Text Integer | TooDeep Text
  deriving (Eq, Ord, Show)

-- | A term is the fixed point of its layer.
newtype Term = Term { layer :: TermF Term }
  deriving (Eq, Ord)

instance Show Term where show = T.unpack . printed term

cata :: (TermF a -> a) -> Term -> a
cata algebra = algebra . fmap (cata algebra) . layer

flat :: Double -> Term
flat = Term . Flat

absent :: Term
absent = Term Absent

-- * The literal

-- | The form of a term. Its parser builds each 'Piecewise' in normal form.
term :: Form Term
term = Form (write termAsStored) (\place x -> cata (\case Piecewise h ps -> piecewise h ps; other -> Term other) <$> readAt termAsStored place x)

-- | The form of a term as its literal has it, before the normal form.
termAsStored :: Form Term
termAsStored = Form (write layers' . layer) (\place x -> Term <$> readAt layers' place x)
  where layers' = layerOf termAsStored

layerOf :: (Eq a, Show a) => Form a -> Form (TermF a)
layerOf child = variants
  [ ("Flat", Flat <$> field "value" unit value)
  , ("Decay", Decay <$> field "start" (within 0 0.98 number) start <*> field "end" unit end <*> field "end_date" instant endDate
      <*> optionalField (7 * day) "lead_up" (atLeast 1) leadUp <*> optionalField Nothing "start_date" (orNone instant) startDate)
  , ("Curve", Curve <$> field "points" (tupleOf point) points `suchThat` increasing "Curve.points" (map pointAt . points) `suchThat` some "Curve" points)
  , ("Conj", Conj <$> field "terms" (tupleOf child) terms <*> optionalField (-4) "p" exponents p)
  , ("Offset", Offset <$> field "delta" (within (-1) 1 number) shift <*> field "term" child inner)
  , ("Gate", Gate <$> field "gate" child gate <*> field "body" child body)
  , ("Shift", Shift <$> field "delta" span64 delta <*> field "term" child inner)
  , ("Within", Within <$> field "window" (atLeast 1) window <*> field "p" (within (-32) 32 number) p <*> field "term" child inner)
  , ("Importance", Importance <$> field "w" positive w <*> field "term" child inner)
  , ("After", After <$> field "event" (refine text (\s -> if T.null s then Just "must name an event" else Nothing)) event <*> field "anchor" instant anchor <*> field "term" child inner
      <*> field "pending" child pending <*> optionalField Nothing "needs" (orNone (atLeast 1)) needs)
  , ("Recur", Recur <$> field "todo" todoId todo <*> field "anchor" instant anchor <*> field "term" child inner
      <*> field "pending" child pending)
  , ("Periodic", Periodic <$> field "period" (atLeast 1) period <*> field "anchor" instant anchor <*> field "term" child inner)
  , ("Piecewise", Piecewise <$> field "head" child before <*> field "pieces" (tupleOf row) pieces
      `suchThat` increasing "Piecewise.pieces" (map from . pieces))
  , ("OffsetBy", OffsetBy <$> field "delta" child by <*> field "term" child inner)
  , ("Least", Least <$> field "terms" (tupleOf child) terms `suchThat` some "Least" terms)
  , ("Mean", Mean <$> field "members" (tupleOf weighed) members <*> field "p" exponents p `suchThat` some "Mean" members)
  , ("Ref", Ref <$> field "todo" todoId todo)
  , ("RefIn", RefIn <$> field "store" todoId store <*> field "entity" segment todo)
  , ("Absent", pure Absent)
  , ("Call", Call <$> field "definition" hashText definition <*> field "args" (tupleOf argument) args)
  ]
  where
    unit = within 0 1 number
    exponents = within (-32) 0 number
    positive = refine number (\x -> if x > 0 then Nothing else Just "must be more than 0")
    segment = refine text (\s -> if T.null s || T.any (== '/') s then Just "must be a text without /" else Nothing)
    row = only "Piece" (Piece <$> field "at" instant from <*> field "term" child piece)
    weighed = only "Member" (Member <$> field "weight" positive weight <*> field "term" child member)
    point = only "CurvePoint" (CurvePoint <$> field "at" instant pointAt <*> field "value" unit pointValue <*> optionalField "" "label" text label)
    argument = Form
      (\case ATerm a -> write child a; ANumber x -> Float x; AnInstant t -> DateTime t; ASpan s -> TimeDelta s; AnEntity s -> Str s)
      (\place -> \case
        Float x -> Right (ANumber x)
        Int n -> Right (ANumber (fromInteger n))
        DateTime t -> Right (AnInstant t)
        TimeDelta s -> Right (ASpan s)
        Str s -> Right (AnEntity s)
        x -> ATerm <$> readAt child place x)
    atLeast low = refine span64 (\s -> if s >= low then Nothing else Just ("must be at least " <> render (TimeDelta low)))
    span64 = refine timespan (\s -> if abs s < bit 63 then Nothing else Just "must fit in 64 bits of microseconds")
    some name get x = if null (get x) then Just (name <> " needs a member") else Nothing
    increasing name get x = let ts = get x in if and (zipWith (<) ts (drop 1 ts)) then Nothing else Just (name <> " must have increasing instants")
    hashText = Form Str $ \place x -> do
      s <- readAt text place x
      if T.length s == 64 && T.all (\c -> isHexDigit c && not (isUpper c)) s then Right s else Left (place <> " must be 64 hex digits")

-- * The normal form

-- | @mk_piecewise@: nested schedules are spliced, no two neighbours are equal,
-- and a schedule without a piece is its head. A schedule that holds a finding
-- keeps its shape (§7.5).
piecewise :: Term -> [Piece Term] -> Term
piecewise h ps
  | any stuck (h : map piece ps) = Term (Piecewise h ps)
  | otherwise = case dedupe start0 later of
      [] -> start0
      kept -> Term (Piecewise start0 kept)
  where
    (start0, first) = open h
    ends = map (Just . from) (drop 1 ps) ++ [Nothing]
    later = clip Nothing (fmap from (safeHead ps)) first ++ concat (zipWith splice ps ends)
    splice (Piece at t) endsAt = let (h', inside) = open t in
      Piece at (lastOf at h' inside) : clip (Just at) endsAt inside
    lastOf at h' inside = maybe h' piece (safeHead (reverse (takeWhile ((<= at) . from) inside)))
    clip after until' = filter (\q -> maybe True (< from q) after && maybe True (> from q) until')
    open t = case layer t of
      Piecewise h' ps' -> (h', ps')
      _ -> (t, [])
    dedupe previous (q : qs) | piece q == previous = dedupe previous qs
                             | otherwise = q : dedupe (piece q) qs
    dedupe _ [] = []
    safeHead xs = case xs of { x : _ -> Just x; [] -> Nothing }

stuck :: Term -> Bool
stuck = not . null . findingsIn

-- | The findings of the calls that did not expand, in the order of the fields.
findingsIn :: Term -> [Finding]
findingsIn = cata (\case Leaf finding -> [finding]; other -> concat other)

-- | Push each pointwise layer under the schedules of its children, and move
-- the instants of a schedule under a 'Shift'. The meaning stays.
normalize :: Term -> Term
normalize = cata $ \case
  Piecewise h ps -> piecewise h ps
  Shift d t | Piecewise h ps <- layer t ->
    let moved = [(from q - d, Term (Shift d (piece q))) | q <- ps]
     in piecewise (Term (Shift d h)) [Piece at q | (at, q) <- moved]
  l | pointwise l, instants@(_ : _) <- sort (concatMap knots l) ->
        piecewise (Term (fmap headOf l)) [Piece at (Term (fmap (inForce at) l)) | at <- distinct instants]
    | otherwise -> Term l
  where
    pointwise l = case l of
      Conj {} -> True; Least {} -> True; Mean {} -> True; Offset {} -> True
      Gate {} -> True; Importance {} -> True; OffsetBy {} -> True
      _ -> False
    knots t = case layer t of { Piecewise _ ps -> map from ps; _ -> [] }
    headOf t = case layer t of { Piecewise h _ -> h; _ -> t }
    inForce at t = case layer t of
      Piecewise h ps -> foldl (\u q -> if from q <= at then piece q else u) h ps
      _ -> t
    distinct (x : y : rest) | x == y = distinct (y : rest)
    distinct (x : rest) = x : distinct rest
    distinct [] = []

-- * Depth

-- | The depth of a layer is one more than that of its deepest child. A
-- schedule has the depth of its deepest piece.
depth :: Term -> Int
depth = cata $ \case
  Piecewise h ps -> maximum (h : map piece ps)
  l -> if null l then 0 else 1 + maximum l

deepest :: Int
deepest = 192

-- * The hash (SPEC §7.4)

-- | The children of a layer, in the order of their fields.
children :: Term -> [Term]
children = toList . layer

hashOf :: Term -> Text
hashOf = hashOfLiteral . write termAsStored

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

-- | The own bytes of the outermost layer, and the children it names.
own :: Literal -> (B.ByteString, [Literal])
own literal = case literal of
  Apply "Arg" args' -> (nameBytes "Arg" <> parameter args', [])
  Apply constructor args' -> let parts = map keyed args' in (nameBytes constructor <> foldMap fst parts, concatMap snd parts)
  other -> error ("not a layer of a term: " ++ show other)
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
      Apply "Arg" fields | Just (Str sort') <- lookup (Just "sort") fields, sort' /= "term" -> (parameter fields, [])
      _ -> ("C", [x])
    parameter fields = case (lookup (Just "index") fields, lookup (Just "sort") fields) of
      (Just (Int i), Just (Str s)) -> "A" <> build (Builder.word16BE (fromInteger i)) <> encodeUtf8 (T.take 1 s)
      _ -> error "a parameter has an index and a sort"
    nameBytes s = build (Builder.word8 (fromIntegral (T.length s))) <> encodeUtf8 s
    count n = build (Builder.word64BE (fromIntegral n))
    wide n = B.pack [fromInteger (n `shiftR` (8 * k)) | k <- [15, 14 .. 0]]
    build = L.toStrict . Builder.toLazyByteString
    bytesOfHex (a : b : rest) = read ("0x" ++ [a, b]) : bytesOfHex rest
    bytesOfHex _ = []

-- | The least of several demands: one alone is itself, and none is absent.
leastOf :: [Term] -> Term
leastOf several = case nub several of
  [] -> absent
  [one] -> one
  distinct -> Term (Least distinct)
