-- | Laws of SPEC §9 that this program can break, that no vector file states, and
-- that the command line does not show.
module Laws (laws) where

import Data.List (mapAccumL)
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Maybe (isJust)
import qualified Data.Text as T
import Test.QuickCheck
import Test.QuickCheck.Random (mkQCGen)

import Again (Tables (..), list, noTables)
import Body (limitByDefault)
import Chain (compile, normalize)
import Definition (Defined (..))
import Env
import Event
import Flow
import Fold (Moment (..), sideOf)
import Form hiding (instant)
import Generate
import Goals
import Join
import Kept (Table, kept)
import Literal
import Meaning
import Object (nameOf)
import Plan hiding (share, value)
import Script
import Series
import Standing (everything)
import Term
import Todo (effectsOf, todos)
import Union (over)
import View (Entry (..), Reading (..), entries, inListOrder)

-- | Whether each law holds on cases drawn from a seed.
laws :: Int -> IO Bool
laws seed = and <$> traverse holds
  [ ("law 13: compiling a term keeps its meaning", compiled)
  , ("the normal form keeps the meaning", normalize `agrees` id)
  , ("the normal form of a normal form is itself", property (aTerm \t -> normalize (normalize t) == normalize t))
  , ("a term is the parse of its print", property (aTerm \t -> parsed term (printed form t) == Right t))
  , ("law 18: Absent is the identity of Conj", (\t -> conj [t, absent]) `agrees` (\t -> conj [t]))
  , ("law 26: Least is a semilattice", semilattice)
  , ("the next change is the first one", firstChange)
  , ("law 136: the order of the addresses does not show", mapSize (min 20) unordered)
  , ("a plan reads the deadline of the spec in force", mapSize (min 20) deadlineInForce)
  , ("no miss raises the reading of a goal", mapSize (min 20) missesRaiseNothing)
  , ("a cata through a table is the cata", keptMeaning)
  , ("a list through its tables is the list", mapSize (min 20) keptList)
  ]
  where
    arguments = stdArgs { replay = Just (mkQCGen seed, 0), maxSuccess = 500, chatty = False }
    conj ts = Term (Conj ts (-4))
    holds (name, law) = do
      result <- quickCheckWithResult arguments law
      putStrLn (name ++ ": " ++ if isSuccess result then show (numTests result) ++ " cases" else output result)
      pure (isSuccess result)

compiled :: Property
compiled = everywhere \t env now ->
  meaning nothingBound (compile env t) now `close` meaning env t now

semilattice :: Property
semilattice = aTerm \a -> aTerm \b -> aTerm \c -> forAllBlind world \env -> times a \now ->
  let least ts = meaning env (Term (Least ts)) now
  in and
       [ least (a :| [b]) == least (b :| [a])
       , least (a :| [a]) == least (a :| [])
       , least (a :| [absent]) == least (a :| [])
       , least (Term (Least (a :| [b])) :| [c]) == least (a :| [b, c]) ]

-- | What a reader sees is the same up to the next change, and differs at it.
firstChange :: Property
firstChange = aTerm \t -> exact t ==> times t \now -> forAll (elements [Down, Nearest, Up]) \how ->
  let see = observe (Observation 100 how) . meaning nothingBound t
      same = all (\i -> see i == see now)
  in case nextChange (Observation 100 how) t now of
       ChangesAt i -> and
         [ i > now
         , see i /= see now
         , same [now + (i - now) * k `div` 40 | k <- [0 .. 39]]
         , same [i - 1] ]
       Never -> same [now + k * 6 * hour | k <- [0 .. 400]]
       Bounded -> False

unordered :: Property
unordered = forAllBlind script \s -> forAllBlind script \s' ->
  let known = [Address Nothing (graph s), Address (Just (nameOf (genesisOf 1))) (graph s'), Address Nothing (graph s')]
      rows addresses = joinedRows limitByDefault M.empty addresses (Moment s.asked everything)
  in forAllBlind (shuffle known) \other -> rows other == rows known

-- | A todo whose spec was revised has the course, the effects and the price of a
-- todo that had the last spec alone, in two stores in which the same todos link.
deadlineInForce :: Property
deadlineInForce =
  forAllBlind script \s -> forAll (elements (universe 0)) \x ->
  aSpec \before -> aSpec \d ->
  forAll instantIn \early -> forAll (choose (0, 9 * day)) \later ->
  let final = maximum (early : [writtenAt w | Say _ w <- s.acts]) + 1
      now = final + later
      g = nameOf (genesisOf 0)
      n = (Just g, x)
      revised t f = Say Here (Writes 0 (about x t "ada" (SpecRevised (asTerm f))))
      holding revisions = graph s { acts = s.acts ++ Meet Here : revisions }
      planOf dag = goals limitByDefault M.empty dag (Moment now everything)
      linking dag =
        [node e | e@Entry { value = Reads _ _ } <- entries limitByDefault M.empty dag (Moment now everything)]
      once = holding [revised final d]
      alone = planOf once
      both = holding [revised early before, revised final d]
      twice = planOf both
      answers plan = [answer f.course t | Just f <- [M.lookup n (facts plan)], t <- instants]
      instants = now : [i | b <- breaks d, i <- [instant b, instant b + 1], i >= now]
        ++ [now + k * day `div` 2 | k <- [1 .. 20]]
      does plan = map effects <$> M.lookup n (works plan)
      idle = all (null . targets) (effectsOf (sideOf todos once) (Moment now everything) (g, x))
      worth = priceOf 0.5 twice now n n
      missed = case (d, M.lookup n (facts twice)) of
        (Term Decay { endDate = ends }, Just (Situation c (Just _)))
          | ends < now, not (divided x s) ->
              answer c now === Missed (meaning nothingBound d ends)
                .&&. counterexample "the price is not 1" (not idle || all (== 1) worth)
        _ -> property True
  in linking both == linking once ==> answers twice === answers alone
       .&&. counterexample "the effects differ" (does twice == does alone)
       .&&. missed
  where
    writtenAt = \case Writes _ e -> e.at; Defines _ word -> word.at
    -- A todo with sub-todos has a function that is not its spec alone.
    divided x s = or
      [ not (null record.subtodos.given)
      | Say _ (Writes _ About { todo = y, payload = Is record }) <- s.acts, y == x
      , let _ = record :: Authored Term ]

-- | A goal reads no more where a deadline passed than where the same deadline is
-- still to come.
missesRaiseNothing :: Property
missesRaiseNothing = forAllBlind script \s -> forAll (elements days) \k ->
  let t = s.asked + k * day
      plan = goals limitByDefault M.empty (graph s) (Moment s.asked everything)
      readBy o = tree o (level o s.asked M.empty (\_ _ -> 1)) t
      -- The action with its deadline after the instant that is read.
      spared act = case (doing act, effects act) of
        (DoneAt _, _) -> Nothing
        (_, Due ends moves) | ends < t -> Just (Action (Due (t + 1) moves) (doing act))
        _ -> Nothing
  in conjoin
       [ counterexample (show (top, a, missed, other)) (missed `atMostAs` other)
       | top <- M.keys (facts plan) ++ M.keys (groups plan)
       , let o = objective plan top
       , (a, act) <- M.toList (actions o)
       , Just act' <- [spared act]
       , let missed = readBy o
             other = readBy o { actions = M.insert a act' (actions o) } ]
  where
    atMostAs a b = isJust a == isJust b && and ((\x y -> x <= y + 1e-9) <$> a <*> b)

-- * How a law is stated

-- | Two readings of a term mean the same, in every environment and at every
-- instant.
agrees :: (Closed -> Closed) -> (Closed -> Closed) -> Property
agrees f g = everywhere \t env now -> meaning env (f t) now `close` meaning env (g t) now

-- | Law 51, for the algebra of 'meaning' as it stands: a table that another term
-- filled, without some of its pairs, gives the meaning of this term.
keptMeaning :: Property
keptMeaning = aTerm \other -> forAllBlind infiniteList \stays -> everywhere \t env now ->
  let through = kept (hashOf . asTerm) (over @Means (means env))
      table = without stays (snd (through M.empty other))
  in fst (through table t) now == meaning env t now

-- | Laws 51 and 58, for the question @list@: a reader asks after each act of a
-- script, at one of two instants, with the tables of the last answer without
-- some of their pairs. Each answer is the answer of the definition.
keptList :: Property
keptList = forAllBlind script \s -> forAllBlind (infiniteListOf (elements [s.asked, s.asked + day])) \instants ->
  forAllBlind infiniteList \stays ->
    let stores = [graph s { acts = take n s.acts } | n <- [0 .. length s.acts]]
        ask tables (dag, now, keep) = (after, (now, rows, defined now dag))
          where (rows, after) = list now dag (dropped keep tables)
        defined now dag =
          [(node e, value e) | e <- inListOrder (entries limitByDefault M.empty dag (Moment now everything))]
        answers = snd (mapAccumL ask noTables (zip3 stores instants stays))
    in counterexample (show s) (conjoin [rows === definition | (_, rows, definition) <- answers])
  where
    dropped (InfiniteList stays _) t =
      Tables (without stays t.events) (without stays t.mentions) (without stays t.readings)

-- | A table without the pairs whose places say so.
without :: [Bool] -> Table k a -> Table k a
without stays = M.fromDistinctAscList . map snd . filter fst . zip stays . M.toAscList

everywhere :: (Closed -> Env -> Time -> Bool) -> Property
everywhere law = aTerm \t -> forAllBlind world \env -> times t \now -> law t env now

aTerm :: Testable p => (Closed -> p) -> Property
aTerm = forAllShow closed (printed form &. T.unpack)

-- | A decay, or any closed term.
aSpec :: Testable p => (Closed -> p) -> Property
aSpec = forAllShow (oneof [decay, closed]) (printed form &. T.unpack)
  where
    decay = (\from to' ends lead -> Term (Decay from to' ends lead Nothing))
      <$> (min 0.98 <$> share) <*> share <*> instantIn <*> spanIn

-- | An instant of any kind, or one at or beside a break of the term.
times :: Testable p => Closed -> (Time -> p) -> Property
times t = forAll (oneof (instantIn : [elements near | not (null near)]))
  where near = [i | b <- breaks t, i <- [instant b - 1, instant b, instant b + 1]]

close :: Value -> Value -> Bool
close a b = isJust a == isJust b && and ((\x y -> abs (x - y) <= 1e-9) <$> a <*> b)
