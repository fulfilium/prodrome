-- | SPEC §6, "A schema may be declared": a schema given as a text.
--
-- An event of a declared schema is its literal, in the canonical spelling.
module Declared
  ( Declaration (..), Type (..), Ranking (..), admit, declared, holding, priceOf ) where

import Data.Bifunctor (bimap)
import Data.List (nub, sort, sortOn)
import qualified Data.Map as M
import Data.Maybe (fromMaybe)
import qualified Data.Set as S
import Data.Text (Text)
import qualified Data.Text as T

import Fold
import Form
import Literal
import Object (nameForm)
import Term (Term, absent, leastOf, term)

data Declaration = Declaration { key :: Text, kinds :: [Kind], registers :: [Register] } deriving (Eq, Show)
data Kind = Kind { kindName :: Text, fields :: [(Text, Type)] } deriving (Eq, Show)
data Register = Register { registerName :: Text, ranking :: Ranking, inflationary :: Bool, by :: [(Text, Text)] } deriving (Eq, Show)

data Type
  = Text | Integer | Real | Instant | Term
  | Reference { to :: Maybe Text }
  | Enum { alternatives :: [Text] }
  | List { item :: Type }
  deriving (Eq, Show)

data Ranking = Discrete' | Total { least :: Maybe Literal } | Machine { covers :: [(Text, Text)] } | Inclusion deriving (Eq, Show)

declaration :: Form Declaration
declaration = only "Schema" $ Declaration <$> field "key" text key <*> field "events" (tupleOf kindForm) kinds
  <*> field "registers" (tupleOf registerForm) registers
  where
    kindForm = only "Event" (Kind <$> field "name" text kindName <*> field "fields" (tupleOf fieldForm) fields)
    fieldForm = only "Field" ((,) <$> field "name" text fst <*> field "type" typeForm snd)
    registerForm = only "Register" $ Register <$> field "name" text registerName <*> field "order" rankingForm ranking
      <*> field "inflationary" boolean inflationary
      <*> field "writes" (tupleOf (only "Write" ((,) <$> field "event" text fst <*> field "field" text snd))) by

typeForm :: Form Type
typeForm = sumOf called' $
  [(T.pack (show t), pure t) | t <- [Text, Integer, Real, Instant, Term]] ++
  [ ("Reference", Reference <$> leftOut "to" text to)
  , ("Enum", Enum <$> field "alternatives" (tupleOf text) alternatives)
  , ("List", List <$> field "item" typeForm item) ]
  where called' = T.takeWhile (/= ' ') . T.pack . show

rankingForm :: Form Ranking
rankingForm = sumOf (\case Discrete' -> "Discrete"; Total _ -> "Total"; Machine _ -> "Machine"; Inclusion -> "Inclusion")
  [ ("Discrete", pure Discrete')
  , ("Total", Total <$> leftOut "least" (Form id (const Right)) least)
  , ("Machine", Machine <$> field "covers" (tupleOf (Form (\(a, b) -> Tuple [Str a, Str b]) pair)) covers)
  , ("Inclusion", pure Inclusion) ]
  where pair place = \case Tuple [Str a, Str b] -> Right (a, b); _ -> Left (place <> " holds pairs of names")

-- | §6. The laws that a declaration keeps, in order. The first that fails
-- names the refusal.
admit :: Text -> Either Why Declaration
admit source = do
  d <- parsed declaration source
  maybe (Right d) Left (lookup False (laws d))
  where
    laws d =
      [ (printed declaration (sorted d) == source, "canonical: the text is not its own canonical print")
      , (unique names && all (unique . map fst . fields) (kinds d) && unique (map registerName (registers d))
          && all unique [alts | (_, t) <- everyField d, Enum alts <- [innermost t]]
          && all (unique . map fst . by) (registers d) && all unique [cs | Register {ranking = Machine cs} <- registers d]
          && not (any (`elem` reserved ++ [n | holdsTerm, n <- constructors]) names), "unique: a name is taken")
      , (all ((== Just Text) . lookup (key d) . fields) (kinds d), "key: an event has no text field of the key")
      , (all (\k -> lookup "at" (fields k) == Just Instant && lookup "actor" (fields k) == Just Text) (kinds d), "stamp: an event has no at or no actor")
      , (and [n `elem` names | (_, t) <- everyField d, Reference (Just n) <- [innermost t]] && all (typed d) (registers d), "typing: a register is not written by fields of its type")
      , (and [acyclic cs | Register {ranking = Machine cs} <- registers d], "acyclic: a machine's covers have a cycle")
      , (all (bottomed d) (filter inflationary (registers d)), "bottom: an inflationary register needs an order with a least value")
      ]
      where names = map kindName (kinds d)
            holdsTerm = any ((== Term) . innermost . snd) (everyField d)
    sorted d = d { kinds = [k { fields = [(n, inOrder t) | (n, t) <- fields k] } | k <- sortOn kindName (kinds d)]
                 , registers = [r { by = sort (by r), ranking = case ranking r of Machine cs -> Machine (sort cs); o -> o } | r <- sortOn registerName (registers d)] }
    inOrder = \case Enum alts -> Enum (sort alts); List t -> List (inOrder t); t -> t
    unique xs = nub xs == xs

everyField :: Declaration -> [(Text, Type)]
everyField = concatMap fields . kinds

innermost :: Type -> Type
innermost = \case List t -> innermost t; t -> t

-- | The one type of the fields that write a register.
typeOf :: Declaration -> Register -> Maybe Type
typeOf d r = case nub [M.lookup f (M.fromList (fields k)) | (e, f) <- by r, k <- filter ((== e) . kindName) (kinds d)] of
  [t] | all ((`elem` map kindName (kinds d)) . fst) (by r) -> t
  _ -> Nothing

typed :: Declaration -> Register -> Bool
typed d r = case (ranking r, typeOf d r) of
  (_, Nothing) -> False
  (Discrete', _) -> True
  (Total Nothing, Just t) -> t `elem` [Integer, Real]
  (Total (Just (Int _)), Just t) -> t == Integer
  (Total (Just x@(Float _)), Just t) -> t == Real && readAt realForm "" x == Right x
  (Total _, _) -> False
  (Machine cs, Just (Enum alts)) -> all (\(a, b) -> a `elem` alts && b `elem` alts) cs
  (Machine _, _) -> False
  (Inclusion, Just t) -> case t of List _ -> True; _ -> False

acyclic :: [(Text, Text)] -> Bool
acyclic cs = null [() | (a, b) <- cs, a == b || reaches cs b a]

-- | The transitive closure of the covers.
reaches :: [(Text, Text)] -> Text -> Text -> Bool
reaches cs a b = go [a] S.empty
  where go todo seen = case filter (`S.notMember` seen) todo of
          [] -> False
          x : rest -> let next = [u | (l, u) <- cs, l == x] in b `elem` next || go (next ++ rest) (S.insert x seen)

bottomed :: Declaration -> Register -> Bool
bottomed d r = case (ranking r, typeOf d r) of
  (Total (Just _), _) -> True
  (Inclusion, _) -> True
  (Machine cs, Just (Enum alts)) -> or [all (\b -> a == b || reaches cs a b) alts | a <- alts]
  _ -> False

reserved, constructors :: [Text]
reserved = T.words "Genesis Change Snapshot Sealed Woven Signed KeyAdded KeyRevoked None True False datetime timedelta"
constructors = T.words "Absent After Arg Call Conj Curve CurvePoint Decay Flat Gate Importance Least Mean Member Offset OffsetBy Periodic Piece Piecewise Recur Ref RefIn Shift Within"

-- | The schema that a declaration gives. A policy is asked about each event.
declared :: Declaration -> Schema Literal Register
declared d = Schema
  { events = sumOf constructorOf [(kindName k, Apply (kindName k) <$> traverse (one k) (fields k)) | k <- kinds d]
  , entity = \e -> case valueAt (key d) e of Str s -> s; _ -> ""
  , stamped = \e -> case (valueAt "at" e, valueAt "actor" e) of (DateTime t, Str who) -> (t, who); _ -> (0, "")
  , asks = const True
  , writing = \e -> [r | r <- registers d, constructorOf e `elem` map fst (by r)]
  , order = \r -> let atMost a b = ranked (ranking r) (valueOf r a) (valueOf r b) in case ranking r of
      Discrete' -> Discrete
      _ | inflationary r -> Inflationary atMost
        | otherwise -> Ordered atMost
  , called = registerName
  , cites = \e -> [ (f, n, name) | k <- kinds d, kindName k == constructorOf e, (f, t) <- fields k
                  , Reference (Just n) <- [innermost t], name <- textsIn (valueAt f e) ]
  }
  where
    one k (f, t) = (,) (Just f) <$> field f (atLeast [b | r <- registers d, (kindName k, f) `elem` by r, Total (Just b) <- [ranking r]] (valueForm t)) (valueAt f)
    atLeast bounds form' = refine form' (\x -> case filter (not . (`atMostNumber` x)) bounds of
      [] -> Nothing
      b : _ -> Just ("must be at least " <> render b <> ", got " <> render x))
    textsIn = \case Str s -> [s]; Tuple xs -> concatMap textsIn xs; _ -> []


valueAt :: Text -> Literal -> Literal
valueAt f = \case Apply _ args -> fromMaybe None (lookup (Just f) args); _ -> None

-- | What an event gives a register.
valueOf :: Register -> Literal -> Literal
valueOf r e = maybe None (`valueAt` e) (lookup (constructorOf e) (by r))

ranked :: Ranking -> Literal -> Literal -> Bool
ranked ranking' a b = case ranking' of
  Discrete' -> a == b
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
  Enum alts -> canonical (refine text (\s -> if s `elem` alts then Nothing else Just ("must be one of " <> T.intercalate ", " alts)))
  List t -> Form id (\place -> \case
    Tuple xs -> Tuple <$> traverse (readAt (valueForm t) place) xs
    x -> Left (T.concat [place, " must be a tuple, got ", T.take 40 (render x)]))
  Term -> Form id (\place x -> bimap ((place <> ": ") <>) (write aTerm) (readAt aTerm place x))
  where
    aTerm :: Form Term
    aTerm = term

-- | A finite float with one spelling. No integer is one, and @-0.0@ is none.
realForm :: Form Literal
realForm = Form id $ \place -> \case
  x@(Float r) | not (isNegativeZero r), not (isNaN r), not (isInfinite r) -> Right x
  x -> Left (T.concat [place, " must be a finite float that is not -0.0, got ", T.take 40 (render x)])

-- | The registers that hold terms.
holding :: Declaration -> [Register]
holding d = [r | r <- registers d, fmap innermost (typeOf d r) == Just Term]

-- | §6, "The price of a declared entity": the least of the terms that its
-- registers hold. An entity with no such register written has no price.
priceOf :: Declaration -> Log Literal Register -> Moment -> Entity -> Maybe Term
priceOf d l m x
  | all (null . firstRead l m x) (holding d) = Nothing
  | otherwise = Just $ overTime l m x (holding d) $ \now ->
      leastOf [demand (valueOf r e) | r <- holding d, e <- orElse (firstRead l m x r) (now r)]
  where
    demand v = case v of
      Tuple _ -> leastOf (map demand (sortOn render (nub (leaves v))))
      _ -> either (const absent) id (readAt term "" v)
    leaves = \case Tuple xs -> concatMap leaves xs; v -> [v]
