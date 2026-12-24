{-# LANGUAGE NoFieldSelectors #-}
-- | SPEC §6, "A schema may be declared": a schema given as a text.
--
-- An event of a declared schema is its literal, in the canonical spelling.
module Declared
  ( Declaration (..), Kind (..), Field (..), Register (..), Write (..), Type (..), Ranking (..), Cover (..), admit, declared, holding, priceOf ) where

import Data.Bifunctor (bimap)
import Data.List (find, nub, sort, sortOn)
import Data.Maybe (fromMaybe, isJust, listToMaybe)
import qualified Data.Set as S
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Fold hiding (Order (..), Schema (..))
import qualified Fold
import Form
import Literal
import Object (nameForm)
import Term (Term, absent, leastOf, term)

data Declaration = Schema { key :: Text, events :: [Kind], registers :: [Register] }
  deriving (Eq, Show, Generic)
instance Written Declaration

data Kind = Event { name :: Text, fields :: [Field] }
  deriving (Eq, Show, Generic)
instance Written Kind

data Field = Field { name :: Text, type' :: Type }
  deriving (Eq, Show, Generic)
instance Written Field

data Register = Register { name :: Text, order :: Ranking, inflationary :: Bool, writes :: [Write] }
  deriving (Eq, Show, Generic)
instance Written Register

data Write = Write { event, field :: Text }
  deriving (Eq, Ord, Show, Generic)
instance Written Write

data Type
  = Text
  | Integer
  | Real
  | Instant
  | Term
  | Reference { to :: LeftOut Text }
  | Enum { alternatives :: [Text] }
  | List { item :: Type }
  deriving (Eq, Show, Generic)
instance Written Type

data Ranking
  = Discrete
  | Total { least :: LeftOut Literal }
  | Machine { covers :: [Cover] }
  | Inclusion
  deriving (Eq, Show, Generic)
instance Written Ranking

-- | A value and one just above it.
data Cover = Cover { lower, upper :: Text }
  deriving (Eq, Ord, Show)
instance Written Cover where
  form = Form (\(Cover a b) -> Tuple [Str a, Str b]) \place -> \case
    Tuple [Str a, Str b] -> Right (Cover a b)
    _ -> Left (place <> " holds pairs of names")

-- | §6. The laws that a declaration keeps, in order. The first that fails
-- names the refusal.
admit :: Text -> Either Why Declaration
admit source = do
  d <- parsed form source
  maybe (Right d) Left (lookup False (laws source d))

laws :: Text -> Declaration -> [(Bool, Why)]
laws source d =
  [ (printed form (sorted d) == source, "canonical: the text is not its own canonical print")
  , (all unique namesakes && not (any (`elem` taken) names), "unique: a name is taken")
  , (all (d.key `has` Text) d.events, "key: an event has no text field of the key")
  , (all ("at" `has` Instant) d.events && all ("actor" `has` Text) d.events, "stamp: an event has no at or no actor")
  , (and [n `elem` names | Reference (LeftOut (Just n)) <- types] && all (typed d) d.registers, "typing: a register is not written by fields of its type")
  , (all acyclic machines, "acyclic: a machine's covers have a cycle")
  , (all (bottomed d) (filter (.inflationary) d.registers), "bottom: an inflationary register needs an order with a least value")
  ]
  where
    names = map (.name) d.events
    types = [innermost f.type' | k <- d.events, f <- k.fields]
    machines = [cs | Register {order = Machine cs} <- d.registers]
    taken = reserved ++ (if Term `elem` types then constructors else [])
    has f t k = typeIn k f == Just t
    -- The lists in which each name stands once.
    namesakes = names : map (.name) d.registers
      : map (map (.name) . (.fields)) d.events
      ++ [alts | Enum alts <- types]
      ++ map (map (.event) . (.writes)) d.registers
    unique xs = nub xs == xs

-- | A declaration in the canonical order of its rows.
sorted :: Declaration -> Declaration
sorted d = d { events = map inKind (sortOn (.name) d.events), registers = map inRegister (sortOn (.name) d.registers) }
  where
    inKind k = k { fields = [f { type' = inType f.type' } | f <- k.fields] }
    inType = \case
      Enum alts -> Enum (sort alts)
      List t -> List (inType t)
      t -> t
    inRegister r = r { writes = sort r.writes, order = inOrder r.order }
    inOrder = \case
      Machine cs -> Machine (sort cs)
      o -> o

innermost :: Type -> Type
innermost = \case List t -> innermost t; t -> t

typeIn :: Kind -> Text -> Maybe Type
typeIn k f = listToMaybe [f'.type' | f' <- k.fields, f'.name == f]

-- | The one type of the fields that write a register.
typeOf :: Declaration -> Register -> Maybe Type
typeOf d r = case nub [find ((== w.event) . (.name)) d.events >>= (`typeIn` w.field) | w <- r.writes] of
  [t] -> t
  _ -> Nothing

typed :: Declaration -> Register -> Bool
typed d r = case (r.order, typeOf d r) of
  (_, Nothing) -> False
  (Discrete, _) -> True
  (Total (LeftOut Nothing), Just t) -> t `elem` [Integer, Real]
  (Total (LeftOut (Just (Int _))), Just t) -> t == Integer
  (Total (LeftOut (Just x@(Float _))), Just t) -> t == Real && readAt realForm "" x == Right x
  (Total _, _) -> False
  (Machine cs, Just (Enum alts)) -> all (`elem` alts) (concat [[a, b] | Cover a b <- cs])
  (Machine _, _) -> False
  (Inclusion, Just t) -> case t of List _ -> True; _ -> False

acyclic :: [Cover] -> Bool
acyclic cs = and [a /= b && not (reaches cs b a) | Cover a b <- cs]

-- | The transitive closure of the covers.
reaches :: [Cover] -> Text -> Text -> Bool
reaches cs a b = go S.empty [a]
  where
    go seen todo = case filter (`S.notMember` seen) todo of
      [] -> False
      x : rest -> let next = [u | Cover l u <- cs, l == x] in b `elem` next || go (S.insert x seen) (next ++ rest)

bottomed :: Declaration -> Register -> Bool
bottomed d r = case (r.order, typeOf d r) of
  (Total (LeftOut least), _) -> isJust least
  (Inclusion, _) -> True
  (Machine cs, Just (Enum alts)) -> or [all (\b -> a == b || reaches cs a b) alts | a <- alts]
  (Machine _, _) -> False
  (Discrete, _) -> False

reserved, constructors :: [Text]
reserved = T.words "Genesis Change Snapshot Sealed Woven Signed KeyAdded KeyRevoked None True False datetime timedelta"
constructors = T.words "Absent After Arg Call Conj Curve CurvePoint Decay Flat Gate Importance Least Mean Member Offset OffsetBy Periodic Piece Piecewise Recur Ref RefIn Shift Within"

-- | The schema that a declaration gives. A policy is asked about each event.
declared :: Declaration -> Fold.Schema Literal Register
declared d = Fold.Schema
  { events = oneOf id (map (constructorIn d) d.events)
  , entity = \e -> case valueAt d.key e of Str s -> s; _ -> ""
  , stamped = \e -> case (valueAt "at" e, valueAt "actor" e) of (DateTime t, Str who) -> (t, who); _ -> (0, "")
  , asks = const True
  , writing = \e -> [r | r <- d.registers, constructorOf e `elem` map (.event) r.writes]
  , order = \r -> let atMost a b = ranked r.order (valueOf r a) (valueOf r b) in case r.order of
      Discrete -> Fold.Discrete
      _ | r.inflationary -> Fold.Inflationary atMost
        | otherwise -> Fold.Ordered atMost
  , called = (.name)
  , cites = \e -> [ (f.name, n, cited) | k <- d.events, k.name == constructorOf e, f <- k.fields
                  , Reference (LeftOut (Just n)) <- [innermost f.type'], Str cited <- leaves (valueAt f.name e) ]
  }

-- | An event of one kind. A total register bounds each field that writes it.
constructorIn :: Declaration -> Kind -> Fields Literal Literal
constructorIn d k = tag k.name *> (Apply k.name <$> traverse argument k.fields)
  where
    argument f = (,) (Just f.name) <$> field f.name (atLeast (boundsOf f.name) (valueForm f.type')) (valueAt f.name)
    boundsOf f = [least | Register {order = Total (LeftOut (Just least)), writes = ws} <- d.registers, Write k.name f `elem` ws]
    atLeast bounds form' = refine form' \x -> case filter (not . (`atMostNumber` x)) bounds of
      [] -> Nothing
      least : _ -> Just ("must be at least " <> render least <> ", got " <> render x)

valueAt :: Text -> Literal -> Literal
valueAt f = \case Apply _ args -> fromMaybe None (lookup (Just f) args); _ -> None

-- | What an event gives a register.
valueOf :: Register -> Literal -> Literal
valueOf r e = maybe None ((`valueAt` e) . (.field)) (find ((== constructorOf e) . (.event)) r.writes)

-- | The values in a value that can be a tuple of tuples.
leaves :: Literal -> [Literal]
leaves = \case Tuple xs -> concatMap leaves xs; v -> [v]

ranked :: Ranking -> Literal -> Literal -> Bool
ranked order a b = case order of
  Discrete -> a == b
  Total _ -> atMostNumber a b
  Machine cs -> a == b || or [reaches cs x y | Str x <- [a], Str y <- [b]]
  Inclusion -> prints a `S.isSubsetOf` prints b
  where prints = \case Tuple xs -> S.fromList (map render xs); _ -> S.empty

atMostNumber :: Literal -> Literal -> Bool
atMostNumber a b = case (a, b) of
  (Int x, Int y) -> x <= y
  (Float x, Float y) -> x <= y
  _ -> False

valueForm :: Type -> Form Literal
valueForm = \case
  Text -> canonical text
  Integer -> canonical integer
  Real -> realForm
  Instant -> canonical instant
  Reference _ -> canonical nameForm
  Enum alts -> canonical (refine text \s -> if s `elem` alts then Nothing else Just ("must be one of " <> T.intercalate ", " alts))
  List t -> Form id \place -> \case
    Tuple xs -> Tuple <$> traverse (readAt (valueForm t) place) xs
    x -> Left (T.concat [place, " must be a tuple, got ", T.take 40 (render x)])
  Term -> Form id \place x -> bimap ((place <> ": ") <>) (write (term :: Form Term)) (readAt term place x)

-- | A finite float with one spelling. No integer is one, and @-0.0@ is none.
realForm :: Form Literal
realForm = Form id \place -> \case
  x@(Float r) | not (isNegativeZero r), not (isNaN r), not (isInfinite r) -> Right x
  x -> Left (T.concat [place, " must be a finite float that is not -0.0, got ", T.take 40 (render x)])

-- | The registers that hold terms.
holding :: Declaration -> [Register]
holding d = [r | r <- d.registers, fmap innermost (typeOf d r) == Just Term]

-- | §6, "The price of a declared entity": the least of the terms that its
-- registers hold. An entity with no such register written has no price.
priceOf :: Declaration -> Log Literal Register -> Moment -> Entity -> Maybe Term
priceOf d l m x
  | all (null . firstRead l m x) (holding d) = Nothing
  | otherwise = Just $ overTime l m x (holding d) \now ->
      leastOf [demand (valueOf r e) | r <- holding d, e <- orElse (firstRead l m x r) (now r)]
  where
    demand = \case
      v@(Tuple _) -> leastOf (map demand (sortOn render (nub (leaves v))))
      v -> either (const absent) id (readAt term "" v)
