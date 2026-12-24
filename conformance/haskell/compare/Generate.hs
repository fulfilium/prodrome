-- | Random stores, and how a store that shows a difference gets smaller.
--
-- A 'Script' is what two writers do: each writes, reads the objects of the
-- other, or attests its store. Its meaning is a graph, so each graph that it
-- gives is one that writers can make.
module Generate (Script (..), Act (..), Write (..), Damage (..), script, smaller, graph, genesisOf, universe, closed, world, instantIn, spanIn, share) where

import Control.Monad (foldM)
import Data.Coerce (Coercible, coerce)
import Data.Foldable (toList)
import qualified Data.Map as M
import Data.List (nub, sort)
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.List.NonEmpty as NE
import Data.Maybe (isJust)
import Data.Text (Text)
import qualified Data.Text as T
import Test.QuickCheck

import Body
import Dag
import Definition
import Env
import Event
import Fold (Schema (events))
import Form hiding (suchThat)
import Literal
import Object (Name, Object (Genesis), nameOf)
import qualified Store
import Term
import Todo (todos)
import Union (split, type (:<))

-- | What one of the two writers does.
data Act = Say Bool Write | Meet Bool | Attest Bool deriving (Eq, Show)

-- | A write to one of the two prodromes.
data Write = Writes Int Event | Defines Int Defined deriving (Eq, Show)

-- | What befalls the files of a store. A number chooses an object.
data Damage = Lost Int | Changed Int | Torn Int | Stray deriving (Eq, Show)

data Script = Script { acts :: [Act], asked :: Time, doubted :: Bool, damage :: [Damage] } deriving (Eq, Show)

-- * The graph of a script

genesisOf :: Int -> Object
genesisOf n = Genesis (T.pack ("p" ++ show n)) (T.pack (replicate 31 '0' ++ show n))

-- | The todos of each prodrome.
universe :: Int -> [Text]
universe n = if n == 0 then ["a", "b", "c", "d"] else ["x", "y"]

-- | The union of what the two writers hold at the end. A write that the store
-- refuses adds nothing.
graph :: Script -> Dag
graph s = uncurry M.union (foldl step (start, start) (acts s))
  where
    start = M.fromList [(nameOf o, o) | n <- [0, 1], uses n, let o = genesisOf n]
    uses n = n == 0 || or [n == m | Say _ w <- acts s, let m = case w of Writes k _ -> k; Defines k _ -> k]
    step held = \case
      Say who w -> on who (\dag -> put dag (case w of
        Writes n e -> Store.append todos (nameOf (genesisOf n)) e dag
        Defines n d -> Store.append definitions (nameOf (genesisOf n)) d dag)) held
      Meet who -> on who (const (uncurry M.union held)) held
      Attest who -> on who (\dag -> put dag (Store.snapshot (nameOf (genesisOf 0)) dag)) held
    on first f (a, b) = if first then (f a, b) else (a, f b)
    put dag = \case Right (name, Just o) -> M.insert name o dag; _ -> dag

-- * Values

instantIn :: Gen Time
instantIn = do
  quarter <- choose (0, 80)
  extra <- frequency [(8, pure 0), (1, choose (-2, 2)), (1, choose (0, 6 * hour))]
  pure (fromCivil (2026, 1, 1) + quarter * 6 * hour + extra)

-- The generators of a number, a span and a name give the type of the field.
spanIn :: Coercible Span a => Gen a
spanIn = coerce <$> frequency @Span [(1, pure 1), (6, (* (12 * hour)) <$> choose (1, 14)), (1, choose (1, 5 * day))]

share :: Coercible Double a => Gen a
share = coerce <$> frequency @Double [(1, pure 0), (1, pure 1), (6, (/ 100) . fromInteger <$> choose (1, 99)), (1, choose (0, 1))]

positive :: Gen Portion
positive = share `suchThat` (> 0)

exponentIn :: Coercible Double a => Gen a
exponentIn = coerce <$> elements @Double [-4, -4, 0, -1, -0.5, -2.5, -12, -32]

some' :: Gen a -> Gen (NonEmpty a)
some' g = choose (1, 3) >>= \n -> liftA2 (:|) g (vectorOf (n - 1) g)

-- * Terms

-- | A body, the sort of each of its parameters, and its name.
type Known = [(Name, [Text])]

-- | A term of a prodrome, which may call the bodies that it is given.
termIn :: Int -> Known -> Int -> Gen Term
termIn home known size
  | size <= 0 = leaf
  | otherwise = frequency
      [ (3, leaf)
      , (2, Term <$> (Mean <$> some' (Member <$> elements [1, 1, 2, 0.5] <*> part) <*> exponentIn))
      , (2, conj)
      , (1, Term . Least <$> some' part)
      , (2, Term <$> (Offset <$> (subtract 1 . (* 2) <$> share) <*> part))
      , (2, Term <$> (Gate <$> part <*> part))
      , (2, Term <$> (OffsetBy <$> part <*> part))
      , (1, Term <$> (Importance <$> elements [5.0e-324, 0.5, 1, 2, 3] <*> part))
      , (2, Term <$> (Shift <$> oneof [spanIn, negate <$> spanIn] <*> part))
      , (1, Term <$> (Within <$> spanIn <*> elements [-32, -4, -1, 0, 1, 32] <*> part))
      , (2, Term <$> (After <$> entity' <*> instantIn <*> part <*> part <*> oneof [pure Nothing, Just <$> spanIn]))
      , (2, Term <$> (Recur <$> entity' <*> instantIn <*> part <*> part))
      , (2, Term <$> (Periodic <$> spanIn <*> instantIn <*> part))
      , (2, schedule)
      , (if null known then 0 else 4, call)
      ]
  where
    part = termIn home known (size `div` 2)
    conj = Term <$> (Conj <$> (choose (0, 3) >>= (`vectorOf` part)) <*> exponentIn)
    entity' :: Coercible Text a => Gen a
    entity' = coerce <$> elements (universe home)
    schedule = piecewise <$> part <*> (toList <$> rows (\at -> Piece at <$> part))
    rows :: (Time -> Gen a) -> Gen (NonEmpty a)
    rows make = NE.nub . NE.sort <$> some' instantIn >>= traverse make
    leaf = frequency
      [ (3, flat <$> share)
      , (3, Term <$> (Decay <$> (min 0.98 <$> share) <*> share <*> instantIn <*> spanIn <*> oneof [pure Nothing, Just <$> instantIn]))
      , (1, Term . Curve . Rising <$> rows (\at -> CurvePoint at <$> share <*> elements ["", "it's"]))
      , (1, pure absent)
      , (4, Term . Ref <$> frequency [(12, entity'), (1, pure "nobody")])
      , (1, Term <$> (elements [0, 1] >>= \n -> RefIn . TodoId <$> frequency [(9, pure (nameOf (genesisOf n))), (1, pure "elsewhere")] <*> (Segment <$> elements (universe n))))
      ]
    call = elements known >>= \(name, sorts') -> Term . Call (Digest name) <$> traverse argument sorts'
    argument = \case
      "unit" -> ANumber <$> share
      "real" -> ANumber <$> elements [-4, -1, 0, 0.5]
      "instant" -> AnInstant <$> instantIn
      "span" -> ASpan <$> spanIn
      "entity" -> AnEntity <$> entity'
      _ -> ATerm <$> part

-- | A term without a reference or a call, which has a meaning by itself.
closed :: Gen Closed
closed = cata (called . split) <$> (choose (0, 8) >>= termIn 0 [])
  where
    called = either (\(Call _ _) -> absent) (referred . split)
    referred = either (\(Ref _) -> flat 0.5) (either (\(RefIn _ _) -> absent) smart . split)

-- | What a term can read of the world.
world :: Gen Env
world = do
  states <- vectorOf 4 (choose (0, 2) >>= (`vectorOf` oneof [pure StillOpen, Done <$> instantIn, Dropped <$> instantIn]))
  tended <- vectorOf 4 (choose (0, 2) >>= (`vectorOf` instantIn))
  let at xs x = M.findWithDefault [] x (M.fromList (zip (universe 0) xs))
  pure (Env (at states) (at (map sort tended)))

-- | A body: the literal of a term, with parameters in the place of some fields.
bodyIn :: Known -> Gen Body
bodyIn known = oneof [elements fixed, drawn `suchThatMap` id]
  where
    fixed = [b | Right b <- map (parsed bodyForm)
      [ "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))"
      , "Decay(start=0.55, end=0.05, end_date=Arg(index=0, sort='instant'), lead_up=Arg(index=1, sort='span'), start_date=None)"
      , "Recur(todo=Arg(index=0, sort='entity'), anchor=datetime(2026, 1, 3, 0, 0, 0), term=Flat(value=Arg(index=1, sort='unit')), pending=Arg(index=2, sort='term'))" ]]
    drawn = do
      literal <- write form <$> (choose (0, 4) >>= termIn 0 known)
      (abstracted, _) <- replaced [] literal
      pure (either (const Nothing) Just (admitBody abstracted))
    replaced sorts' = \case
      Apply c fields -> do
        (fields', sorts'') <- mapAccum (\ss (key, x) -> (\(x', ss') -> ((key, x'), ss')) <$> fieldIn c key ss x) sorts' fields
        whole <- frequency [(5, pure False), (1, pure (c `notElem` ["Member", "Piece", "CurvePoint"] && null [() | Apply "Arg" _ <- map snd fields']))]
        pure (if whole && length sorts'' == length sorts' then parameter' sorts' "term" else (Apply c fields', sorts''))
      Tuple xs -> (\(xs', ss) -> (Tuple xs', ss)) <$> mapAccum replaced sorts' xs
      x -> pure (x, sorts')
    fieldIn c key ss = \case
      Str _ | (c, key) `elem` [("Ref", Just "todo"), ("Recur", Just "todo"), ("After", Just "event")] -> pure (parameter' ss "entity")
      Float _ | key /= Just "p" -> elements [Right "unit", Left ()] >>= \case Right s -> pure (parameter' ss s); _ -> pure (Float 0.5, ss)
      DateTime at -> elements [True, False] >>= \yes -> pure (if yes then parameter' ss "instant" else (DateTime at, ss))
      x -> replaced ss x
    parameter' ss s = (Apply "Arg" [(Just "index", Int (toInteger (length ss))), (Just "sort", Str s)], ss ++ [s])
    mapAccum f s = foldM (\(done', s') x -> (\(x', s'') -> (done' ++ [x'], s'')) <$> f s' x) ([], s)

-- * Scripts

script :: Gen Script
script = do
  n <- frequency [(3, choose (1, 5)), (3, choose (4, 14))]
  steps <- go n []
  Script steps <$> instantIn <*> arbitrary <*> frequency [(5, pure []), (1, choose (1, 2) >>= (`vectorOf` injury))]
  where
    go :: Int -> Known -> Gen [Act]
    go 0 _ = pure []
    go n known = do
      act <- frequency
        [ (12, Say <$> arbitrary <*> (home >>= \h -> Writes h <$> eventIn h known))
        , (2, Say <$> arbitrary <*> (Defines <$> home <*> (Defined <$> elements ["not", "due", "f"] <*> instantIn <*> who <*> bodyIn known <*> pure "")))
        , (3, Meet <$> arbitrary), (1, Attest <$> arbitrary) ]
      (act :) <$> go (n - 1) ([(bodyHash b, sorts b) | Say _ (Defines _ d) <- [act], let b = body' d] ++ known)
    home = frequency [(6, pure 0), (1, pure 1)]
    body' (Defined _ _ _ b _) = b
    injury = oneof [Lost <$> choose (0, 40), Changed <$> choose (0, 40), Torn <$> choose (0, 40), pure Stray]

who :: Gen Text
who = elements ["ada", "ada", "bob"]

eventIn :: Int -> Known -> Gen Event
eventIn home known = do
  x <- elements (universe home)
  at' <- instantIn
  by' <- who
  says <- elements ["", "", "why"]
  let to :: p :< Payloads => p Term -> Event
      to payload = About x at' by' (Is payload) says
      aTerm = choose (0, 6) >>= termIn home known
  frequency
    [ (3, pure (to (Created ("do " <> x)))), (2, pure (to Completed)), (1, pure (to Cancelled)), (1, pure (to Reopened)), (2, pure (to Tended))
    , (9, to . SpecRevised <$> aTerm)
    , (3, (\ms -> to (SpecRevised (Term (Mean ms (-4))))) <$> some' (Member <$> elements [1, 2] <*> grouped))
    , (5, to . EffectsRevised <$> effectsIn)
    , (1, (\k w s -> to (EntryRevised (EntryId (T.replicate 64 "a")) k w s)) <$> elements [Note', Decision, Rule] <*> elements ["so", "é\"'\n"] <*> elements [InForce, Retired])
    , (2, (\t subs -> to (Authored "Note" at' "text" (OrNone t) mempty (OrBlank Nothing) mempty mempty Nothing (OrEmpty subs) mempty)) <$> oneof [pure Nothing, Just <$> aTerm] <*> (choose (0, 2) >>= (`vectorOf` (SubTodo <$> elements ["one", "two"] <*> arbitrary))))
    ]
  where
    grouped = TodoId <$> elements (universe home) >>= \x -> oneof [pure (Term (Ref x)), (\d -> Term (Offset d (Term (Ref x)))) <$> share]
    effectsIn = do
      xs <- chosen <$> vectorOf (length (universe home)) arbitrary
      oneof [Open . M.fromList <$> traverse (\x -> (,) x <$> moveIn) xs, Due <$> instantIn <*> (M.fromList <$> traverse (\x -> (,) x <$> outcomeIn) xs)]
      where chosen keeps = [x | (x, True) <- zip (universe home) keeps]
    moveIn = Move <$> oneof [Closes <$> positive, AtLeast <$> share, AtMost <$> share] <*> frequency [(3, pure 1), (1, positive)]
    outcomeIn = moveIn >>= \m -> Outcome m <$> (share `suchThat` \miss -> case m of Move (AtLeast l) _ -> miss <= l; _ -> True)

-- * Smaller scripts

-- | The scripts that are one step smaller: an act less, a simpler write, or a
-- simpler question.
smaller :: Script -> [Script]
smaller s = concat
  [ [s { acts = as } | as <- shrinkList act (acts s)]
  , [s { damage = ds } | ds <- shrinkList (const []) (damage s)]
  , [s { doubted = False } | doubted s]
  , [s { asked = t } | t <- simplerTime (asked s)] ]
  where
    act = \case
      Say who' w -> [Say True w | not who'] ++ [Say who' w' | w' <- case w of
        Writes n e -> Writes n <$> through event e
        Defines n d -> Defines n <$> through (events definitions) d]
      Meet who' -> [Meet True | not who']
      Attest who' -> [Attest True | not who']

-- | The smaller values of a type are those of its literal that it admits.
through :: Eq a => Form a -> a -> [a]
through form a = [a' | x <- simpler (write form a), Right a' <- [readAt form "" x], a' /= a]

-- | A literal with one of its parts simpler, or with a part in its place.
simpler :: Literal -> [Literal]
simpler = \case
  Apply c fields | c /= "Arg" -> concat
    [ [inner | c `notElem` ["Piece", "Member"], (_, x) <- fields, inner@(Apply _ _) <- [x]]
    , [inner | (_, Tuple xs) <- fields, x <- xs, inner <- case x of Apply k ys | k `elem` ["Piece", "Member"] -> map snd ys; _ -> [x]]
    , [Apply "Flat" [(Just "value", Float 0.5)] | isJust (either (const Nothing) Just (readAt (form @Term) "" (Apply c fields))), c /= "Flat", c /= "Absent"]
    , [Apply c (before ++ (key, x') : after) | (before, (key, x) : after) <- splits fields, x' <- simpler x] ]
  Tuple xs -> Tuple <$> shrinkList simpler xs
  Float x -> Float <$> [y | y <- [0.5, 0, 1, -4, fromIntegral (round (x * 10) :: Integer) / 10], y `plainer` x]
  DateTime t -> DateTime <$> simplerTime t
  TimeDelta t -> TimeDelta <$> [u | u <- [day, 2 * day, t `div` day * day], abs u < abs t]
  Str s | s == "bob" -> [Str "ada"]
        | s == "why" -> [Str ""]
  _ -> []
  where
    splits xs = [splitAt n xs | n <- [0 .. length xs - 1]]
    plainer y x = case (lookup y ranks, lookup x ranks) of
      (Just i, Just j) -> i < j
      (Just _, Nothing) -> True
      _ -> length (show y) < length (show x)
    ranks = zip [0.5, 0, 1, -4] [0 :: Int ..]

simplerTime :: Time -> [Time]
simplerTime t = nub [u | u <- [origin, origin + (t - origin) `div` 2 `div` day * day, (t - origin) `div` day * day + origin, t - day], u < t, u >= origin]
  where origin = fromCivil (2026, 1, 1)
