-- | Random scripts, terms and environments.
--
-- A seed names a store through the draws of these generators. A change of their
-- order gives another store to each seed of 'Known.seeds'.
module Generate (script, closed, world, instantIn, spanIn, share) where

import Control.Monad (foldM)
import Data.Coerce (Coercible, coerce)
import Data.Foldable (toList)
import Data.List (sort)
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.List.NonEmpty as NE
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import Test.QuickCheck

import Body
import Definition
import Env
import Event
import Flow
import Form hiding (suchThat)
import Hex
import Literal
import Object (Actor (..), Name, nameOf)
import Script
import Term hiding (parameter)
import Union (split, type (:<))

-- * Values

instantIn :: Gen Time
instantIn = do
  quarter <- choose (0, 80)
  extra <- frequency [(8, pure 0), (1, choose (-2, 2)), (1, choose (0, 6 * hour))]
  pure (fromCivil (2026, 1, 1) + quarter * 6 * hour + extra)

-- The generators of a number, a span and a name give the type of the field.
spanIn :: Coercible Span a => Gen a
spanIn = coerce <$> frequency @Span
  [ (1, pure 1)
  , (6, (* (12 * hour)) <$> choose (1, 14))
  , (1, choose (1, 5 * day)) ]

share :: Coercible Double a => Gen a
share = coerce <$> frequency @Double
  [ (1, pure 0)
  , (1, pure 1)
  , (6, (/ 100) . fromInteger <$> choose (1, 99))
  , (1, choose (0, 1)) ]

positive :: Gen Portion
positive = share `suchThat` (> 0)

exponentIn :: Coercible Double a => Gen a
exponentIn = coerce <$> elements @Double [-4, -4, 0, -1, -0.5, -2.5, -12, -32]

perhaps :: Gen a -> Gen (Maybe a)
perhaps g = oneof [pure Nothing, Just <$> g]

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
      , (2, Term <$> (After <$> entity' <*> instantIn <*> part <*> part <*> perhaps spanIn))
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
      , (3, Term <$> (Decay <$> (min 0.98 <$> share) <*> share <*> instantIn <*> spanIn <*> perhaps instantIn))
      , (1, Term . Curve . Rising <$> rows (\at -> CurvePoint at <$> share <*> elements ["", "it's"]))
      , (1, pure absent)
      , (4, Term . Ref <$> frequency [(12, entity'), (1, pure "nobody")])
      , (1, elements [0, 1] >>= elsewhere)
      ]
    elsewhere n = (\g x -> Term (RefIn (TodoId g) (Segment x))) <$> storeIn n <*> elements (universe n)
    storeIn n = frequency [(9, pure (digits (nameOf (genesisOf n)))), (1, pure "elsewhere")]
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
    referred = either (\(Ref _) -> flat 0.5) (elsewhere . split)
    elsewhere = either (\(RefIn _ _) -> absent) smart

-- | What a term can read of the world.
world :: Gen Env
world = do
  states <- vectorOf 4 (choose (0, 2) >>= (`vectorOf` stateIn))
  tended <- vectorOf 4 (choose (0, 2) >>= (`vectorOf` instantIn))
  let at xs x = M.findWithDefault [] x (M.fromList (zip (universe 0) xs))
  pure (Env (at states) (at (map sort tended)))
  where stateIn = oneof [pure StillOpen, Done <$> instantIn, Dropped <$> instantIn]

-- | A body: the literal of a term, with parameters in the place of some fields.
bodyIn :: Known -> Gen Body
bodyIn known = oneof [elements fixed, drawn `suchThatMap` id]
  where
    fixed = [b | Right b <- parsed form <$>
      [ "Gate(gate=Arg(index=0, sort='term'), body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))"
      , "Decay(start=0.55, end=0.05, end_date=Arg(index=0, sort='instant'), \
        \lead_up=Arg(index=1, sort='span'), start_date=None)"
      , "Recur(todo=Arg(index=0, sort='entity'), anchor=datetime(2026, 1, 3, 0, 0, 0), \
        \term=Flat(value=Arg(index=1, sort='unit')), pending=Arg(index=2, sort='term'))" ]]
    drawn = do
      literal <- write form <$> (choose (0, 4) >>= termIn 0 known)
      (abstracted, _) <- replaced [] literal
      pure (either (const Nothing) Just (admitBody abstracted))

-- | A literal with parameters in the place of some parts, and the sorts of the
-- parameters. The list that comes in has the sorts of the parts before.
replaced :: [Text] -> Literal -> Gen (Literal, [Text])
replaced before = \case
  Apply c fields -> do
    (fields', after) <- each (\ss (key, x) -> partOf c key ss x &> \(x', ss') -> ((key, x'), ss')) before fields
    whole <- frequency [(5, pure False), (1, pure (isTerm c && all (snd &. isParameter &. not) fields'))]
    pure if whole && length after == length before
      then parameter before "term"
      else (Apply c fields', after)
  Tuple xs -> each replaced before xs &> \(xs', after) -> (Tuple xs', after)
  x -> pure (x, before)
  where
    isTerm = (`notElem` ["Member", "Piece", "CurvePoint"])
    isParameter x = case x of
      Apply "Arg" _ -> True
      _ -> False
    each f ss = foldM (\(done, ss') x -> f ss' x &> \(x', after) -> (done ++ [x'], after)) ([], ss)

partOf :: Text -> Maybe Text -> [Text] -> Literal -> Gen (Literal, [Text])
partOf c key before = \case
  Str _ | (c, key) `elem` [("Ref", Just "todo"), ("Recur", Just "todo"), ("After", Just "event")] ->
    pure (parameter before "entity")
  Float _ | key /= Just "p" -> perhapsA "unit" (Float 0.5)
  DateTime at -> perhapsA "instant" (DateTime at)
  x -> replaced before x
  where
    perhapsA sort' x = do
      yes <- elements [True, False]
      pure (if yes then parameter before sort' else (x, before))

-- | The next parameter.
parameter :: [Text] -> Text -> (Literal, [Text])
parameter before sort' = (Apply "Arg" [(Just "index", Int index), (Just "sort", Str sort')], before ++ [sort'])
  where index = toInteger (length before)

-- * Scripts

script :: Gen Script
script = do
  n <- frequency [(3, choose (1, 5)), (3, choose (4, 14))]
  steps <- go n []
  Script steps <$> instantIn <*> arbitrary <*> frequency
    [(5, pure []), (1, choose (1, 2) >>= (`vectorOf` injury))]
  where
    go :: Int -> Known -> Gen [Act]
    go 0 _ = pure []
    go n known = do
      act <- frequency
        [ (12, Say <$> side <*> (home >>= \h -> Writes h <$> eventIn h known))
        , (2, Say <$> side <*> (Defines <$> home <*> definedIn known))
        , (3, Meet <$> side)
        , (1, Attest <$> side) ]
      let news = [(bodyHash d.body, sorts d.body) | Say _ (Defines _ d) <- [act]]
      (act :) <$> go (n - 1) (news ++ known)
    side = chooseEnum (minBound, maxBound)
    home = frequency [(6, pure 0), (1, pure 1)]
    injury = oneof [Lost <$> object, Changed <$> object, Torn <$> object, pure Stray]
    object = choose (0, 40)

who :: Gen Text
who = elements ["ada", "ada", "bob"]

definedIn :: Known -> Gen Defined
definedIn known =
  Defined <$> elements (map Named ["not", "due", "f"])
    <*> instantIn <*> (Actor <$> who) <*> bodyIn known <*> pure ""

eventIn :: Int -> Known -> Gen Event
eventIn home known = do
  x <- elements (universe home)
  at' <- instantIn
  by' <- who
  says <- elements ["", "", "why"]
  let to :: p :< Payloads => p Term -> Event
      to payload = About x at' by' (Is payload) says
  frequency
    [ (3, pure (to (Created ("do " <> x))))
    , (2, pure (to Completed))
    , (1, pure (to Cancelled))
    , (1, pure (to Reopened))
    , (2, pure (to Tended))
    , (9, to . SpecRevised <$> aTerm)
    , (3, (\ms -> to (SpecRevised (Term (Mean ms (-4))))) <$> some' (Member <$> elements [1, 2] <*> grouped))
    , (5, to . EffectsRevised <$> effectsIn (universe home))
    , (1, (\kind words' standing -> to (EntryRevised entry kind words' standing))
        <$> elements [Note', Decision, Rule] <*> elements ["so", "é\"'\n"] <*> elements [InForce, Retired])
    , (2, (\t subs -> to (authored at' t subs)) <$> perhaps aTerm <*> (choose (0, 2) >>= (`vectorOf` subTodo)))
    ]
  where
    aTerm = choose (0, 6) >>= termIn home known
    grouped = TodoId <$> elements (universe home) >>= \x ->
      oneof [pure (Term (Ref x)), (\d -> Term (Offset d (Term (Ref x)))) <$> share]
    entry = Hex (T.replicate 64 "a")
    subTodo = SubTodo <$> elements ["one", "two"] <*> arbitrary
    authored at t subs =
      Authored "Note" at "text" (OrNone t) mempty (OrBlank Nothing) mempty mempty Nothing (OrEmpty subs) mempty

effectsIn :: [Text] -> Gen Effects
effectsIn todos = do
  xs <- chosen <$> vectorOf (length todos) arbitrary
  oneof
    [ Open . M.fromList <$> traverse (\x -> (,) x <$> moveIn) xs
    , Due <$> instantIn <*> (M.fromList <$> traverse (\x -> (,) x <$> outcomeIn) xs) ]
  where
    chosen keeps = [x | (x, True) <- zip todos keeps]
    moveIn = Move <$> oneof [Closes <$> positive, AtLeast <$> share, AtMost <$> share]
      <*> frequency [(3, pure 1), (1, positive)]
    outcomeIn = moveIn >>= \m -> Outcome m <$> (share `suchThat` below m)
    below m miss = case m of
      Move (AtLeast least) _ -> miss <= least
      _ -> True
