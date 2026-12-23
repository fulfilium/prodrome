-- | SPEC §7.5: bodies, calls and expansion.
--
-- A body is a function of its arguments to a term, and a call is that function
-- at some arguments. 'Plain' is the meaning of a node of a plain expansion:
-- the count of its nodes, the body that it lacks, and the term that it builds
-- at a level. Each part of it follows from the same part of the children,
-- so a parameter reads as the meaning of its argument, and no node is walked
-- once for each place that names it.
module Body
  ( Body (sorts), Bodies, admitBody, bodyForm, expand, Plain (..), plainOf
  , findingsIn, limitByDefault, says ) where

import Control.Applicative ((<|>))
import Control.Monad (unless, when, zipWithM_)
import Data.Bifunctor (first)
import Data.Bits (bit)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (isJust)
import qualified Data.Set as S
import Data.Text (Text)
import qualified Data.Text as T

import Form
import Literal
import Object (Name)
import Term
import Union (Union, split, wider)

-- | An admitted body: its literal, and the sort of each parameter.
data Body = Body { sorts :: [Text], syntax :: Literal } deriving (Eq, Ord, Show)

-- | The bodies that a reader holds, each under its hash.
type Bodies = Map Name Body

-- * What a body must keep

-- | A body is admitted by three rules, and refused by the first that fails. It
-- is also written in the grammar of a term.
admitBody :: Literal -> Either Why Body
admitBody literal = do
  sorts' <- parametersOf (map snd places)
  mapM_ standing places
  mapM_ entityField places
  _ <- readAt (form @Term) "a body" (inBounds literal)
  pure (Body sorts' literal)
  where places = placesOf literal

bodyForm :: Form Body
bodyForm = Form syntax (const admitBody)

-- | A body with a value in place of each parameter and of each number, instant
-- and span, and with a member in place of none. The values are inside every
-- bound, so it parses as a term where the body has the grammar of one: the
-- bounds wait for the expansion.
inBounds :: Literal -> Literal
inBounds = at "" 0
  where
    at name i x = case x of
      _ | Just (_, s) <- parameter x -> of' name i s
      Apply c fields -> Apply c [(key, at (maybe "" id key) i y) | (key, y) <- fields]
      Tuple [] | Just y <- lookup name aMember -> Tuple [y]
      Tuple xs -> Tuple (zipWith (at "") [0 ..] xs)
      Float _ -> of' name i "real"
      Int _ -> of' name i "real"
      DateTime _ -> of' name i "instant"
      TimeDelta _ -> of' name i "span"
      _ -> x
    of' :: Text -> Integer -> Text -> Literal
    of' name i = \case
      "instant" -> DateTime (fromCivil (2026, 1, 1) + i * day)
      "span" -> TimeDelta day
      "entity" -> Str "x"
      "term" -> absent'
      _ -> Float (if name == "p" then -1 else 0.5)
    absent' = Apply "Absent" []
    aMember =
      [ ("terms", absent'), ("members", Apply "Member" [(Just "weight", Float 1), (Just "term", absent')])
      , ("points", Apply "CurvePoint" [(Just "at", DateTime 0), (Just "value", Float 1)]) ]

-- | A field of a layer: its constructor and its name. The arguments of a call
-- are one field, which takes any sort.
type Place = (Text, Text)

-- | Each field of a body that is not a child or a row, with its place.
placesOf :: Literal -> [(Place, Literal)]
placesOf = layerAt ("a body", "body")
  where
    layerAt place = \case
      x@(Apply "Arg" _) -> [(place, x)]
      Apply constructor fields -> (("constructor", constructor), None) : concat [at (constructor, name) x | (key, x) <- fields, let name = maybe "" id key]
      x -> [(place, x)]
    at place = \case
      Tuple xs -> concatMap (at place) xs
      x -> layerAt place x

parameter :: Literal -> Maybe (Int, Text)
parameter = \case
  Apply "Arg" fields | [(Just "index", Int i), (Just "sort", Str s)] <- fields -> Just (fromInteger i, s)
  _ -> Nothing

parametersOf :: [Literal] -> Either Why [Text]
parametersOf literals = do
  unless (map fst used == [0 .. length used - 1]) $ Left "the indices of the parameters must be 0 to n - 1, each with one sort"
  mapM_ (\s -> unless (s `elem` ["term", "unit", "real", "instant", "span", "entity"]) (Left ("no sort " <> s))) (map snd used)
  pure (map snd used)
  where used = S.toAscList (S.fromList [q | Just q <- map parameter literals])

-- | A parameter stands at a field of its sort.
standing :: (Place, Literal) -> Either Why ()
standing (place@(constructor, name), x) = case parameter x of
  Just (_, s) | constructor /= "Call", s `notElem` taken place -> Left (T.concat [constructor, ".", name, " takes no parameter of sort ", s])
  _ -> Right ()

taken :: Place -> [Text]
taken place@(_, name)
  | name == "label" = []
  | place `elem` [("Offset", "delta")] || name `elem` ["value", "start", "end", "p", "w", "weight"] = ["unit", "real"]
  | name `elem` ["end_date", "start_date", "anchor", "at"] = ["instant"]
  | place == ("Shift", "delta") || name `elem` ["lead_up", "window", "needs", "period"] = ["span"]
  | isEntity place = ["entity"]
  | otherwise = ["term"]

isEntity :: Place -> Bool
isEntity place = place `elem` [("After", "event"), ("Recur", "todo"), ("Ref", "todo")]

-- | An entity field holds a parameter, and a body holds no 'RefIn'.
entityField :: (Place, Literal) -> Either Why ()
entityField (place, x) = do
  when (place == ("constructor", "RefIn")) $ Left "a body holds no RefIn"
  when (isEntity place || fst place == "Call" && isName x) $ unless (isJust (parameter x)) $
    Left (T.concat [fst place, ".", snd place, " must be a parameter, and never a name"])
  where isName = \case Str _ | snd place == "args" -> True; _ -> False

-- * The plain expansion

-- | The meaning of a node of a plain expansion.
data Plain = Plain
  { gas :: Integer             -- ^ how many nodes it has
  , missing :: Maybe Name      -- ^ the first body that it calls and nobody holds
  , built :: Int -> Either Trouble Expanded
    -- ^ the term that the smart constructors build where the node is at a level
  }

-- | Why an expansion builds no term: a node is below the last level, or a smart
-- constructor refuses a layer.
data Trouble = Deep | Refused Why

-- | A node over some children. The check of its level is first, then come the
-- children in their order, each one level below, and then its own layer.
node :: Traversable t => t Plain -> (t Expanded -> Either Trouble Expanded) -> Plain
node below layer = Plain (1 + sum (gas <$> below)) (foldr ((<|>) . missing) Nothing below) $ held $ \level ->
  layer =<< traverse (\p -> built p (level + 1)) below

-- | No node is below the last level.
held :: (Int -> Either Trouble a) -> Int -> Either Trouble a
held f level = if level > deepest then Left Deep else f level

leaf :: Finding -> Plain
leaf finding = (node [] (const (Right (Term (Unexpanded finding))))) { missing = lacking }
  where lacking = case finding of { Undefined h -> Just h; _ -> Nothing }

-- | The meaning of a term. Each call in it is a call of the term, which has a
-- leaf of its own where the smart constructors refuse it.
plainOf :: Bodies -> Term -> Plain
plainOf bodies = cata \layer -> case split layer of
  Left (Call (Digest h) args') -> case called bodies h args' of
    Left finding -> leaf finding
    Right p -> p { built = \level -> case built p level of
      Left (Refused why) -> Right (Term (Unexpanded (Unfit h why)))
      other -> other }
  Right open -> node open (Right . rebuild)

-- | A layer from its children, through the smart constructor. A schedule that
-- holds a finding keeps its shape.
rebuild :: Union (Ref : RefIn : Kernel) Expanded -> Expanded
rebuild open = case wider open of
  l@(Is (Piecewise _ _)) | not (null (concatMap findingsIn l)) -> Tree l
  l -> smart l

-- | The findings of the calls that did not expand, in the order of the fields.
findingsIn :: Expanded -> [Finding]
findingsIn = cata \case { Is (Unexpanded finding) -> [finding]; l -> concat l }

-- | A call at some arguments: the finding that its own text gives, or the
-- meaning of its body. A call is one level above its body, and no node.
called :: Bodies -> Name -> [Argument Plain] -> Either Finding Plain
called bodies h args' = do
  Body sorts' literal <- maybe (Left (Undefined h)) Right (M.lookup h bodies)
  either (Left . Unfit h) Right $ fits sorts' args' >> zipWithM_ admits [0 :: Int ..] (zip sorts' args')
  let p = instantiate bodies args' literal
  pure p { built = held (\level -> built p (level + 1)) }

-- | The count and the sorts of the arguments.
fits :: [Text] -> [Argument a] -> Either Why ()
fits sorts' args'
  | length sorts' /= length args' = Left (T.concat [showT (length args'), " arguments for ", showT (length sorts'), " parameters"])
  | otherwise = zipWithM_ sorted [0 :: Int ..] (zip sorts' args')
  where
    sorted i (s, a) = unless (s `elem` kind a) $ Left (T.concat ["argument ", showT i, " is not of sort ", s])
    kind = \case
      ATerm _ -> ["term"]
      ANumber _ -> ["unit", "real"]
      AnInstant _ -> ["instant"]
      ASpan _ -> ["span"]
      AnEntity _ -> ["entity"]

-- | The values that a sort holds.
admits :: Int -> (Text, Argument a) -> Either Why ()
admits i (s, a) = case a of
  ANumber x | s == "unit" && not (0 <= x && x <= 1) -> no ("a unit must be in [0, 1], got " <> T.pack (renderFloat x))
  ASpan d | abs d >= bit 63 -> no "a span must fit in 64 bits of microseconds"
  AnEntity "" -> no "a todo id must not be empty"
  _ -> Right ()
  where no why = Left (T.concat ["argument ", showT i, ": ", why])

-- | A body at some arguments. Each layer of the body is read with its scalar
-- arguments in place, so the form of a layer is its smart constructor.
instantiate :: Bodies -> [Argument Plain] -> Literal -> Plain
instantiate bodies args' = go . scalars
  where
    scalars x = case x of
      Apply "Arg" _ | Just (i, s) <- parameter x, s /= "term" -> write scalarForm (args' !! i)
      Apply name fields -> Apply name (map (fmap scalars) fields)
      Tuple xs -> Tuple (map scalars xs)
      _ -> x
    go x
      | Just (i, _) <- parameter x, ATerm p <- args' !! i = p
      | otherwise = case split <$> readAt form "" x of
          Right (Left (Call (Digest h) given)) -> inside h (map (fmap go) given)
          Right (Right open) -> node (go <$> open) (Right . rebuild)
          Left why -> node (map go (snd (own x))) (const (Left (Refused why)))
    -- A value that a sort refuses here depends on the arguments of the call of
    -- the term, so it refuses that call.
    inside h given = case called bodies h given of
      Right p -> p
      Left finding@(Unfit _ why) | Right () <- maybe (Right ()) (\b -> fits (sorts b) given) (M.lookup h bodies) -> (leaf finding) { built = held (const (Left (Refused why))) }
      Left finding -> leaf finding
    scalarForm = Form (\case
      ANumber x -> Float x; AnInstant t -> DateTime t; ASpan d -> TimeDelta d; AnEntity e -> Str e; ATerm _ -> None) (\_ _ -> Left "")

-- * Expansion

limitByDefault :: Integer
limitByDefault = 49150

-- | A term with no call. The leaf of a call that does not expand holds the
-- finding, and each other layer is rebuilt by its smart constructor.
expand :: Bodies -> Integer -> Term -> Expanded
expand bodies limit = go 0
  where
    go :: Int -> Term -> Expanded
    go d (Tree layer) = case split layer of
      Left (Call (Digest h) args') -> either (Term . Unexpanded) id do
        p <- called bodies h (map (fmap (plainOf bodies)) args')
        mapM_ (Left . Undefined) (missing p)
        when (gas p > limit) $ Left (TooLarge h (gas p))
        first (\case Deep -> TooDeep h; Refused why -> Unfit h why) (built p (d + 1))
      Right open@(Is (Piecewise _ _)) -> rebuild (go d <$> open)
      Right open -> rebuild (go (d + 1) <$> open)

-- | The sentence of a finding.
says :: Finding -> Text
says = \case
  Undefined h -> "definition not held: " <> h
  Unfit h why -> T.concat ["the call does not fit definition ", h, ": ", why]
  TooLarge h n -> T.concat ["the call of definition ", h, " costs ", showT n, " nodes, more than the limit"]
  TooDeep h -> T.concat ["the call of definition ", h, " nests deeper than 192 levels"]

showT :: Show a => a -> Text
showT = T.pack . show
