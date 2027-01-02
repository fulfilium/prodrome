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
import Fold (Moment (..))
import Form hiding (instant)
import Generate
import Goals
import Join
import Kept (Table, kept)
import Literal
import Meaning
import Object (nameOf)
import Plan hiding (Seen (..), value)
import Script
import Series
import Standing (everything)
import Term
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
  , ("law 277: a plan reads the spec in force", mapSize (min 20) specInForce)
  , ("no todo that is done further lowers a goal", mapSize (min 20) doneRaises)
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

-- | A todo whose spec was revised has the levels, the fulfillment and the price
-- of a todo that had the last spec alone, in two stores in which the same todos
-- link.
specInForce :: Property
specInForce =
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
      both = holding [revised early before, revised final d]
      (alone, twice) = (planOf once, planOf both)
      answers plan = [(level o now M.empty n t, done t) | t <- instants]
        where o = objective plan n
              done = fulfilled o now M.empty n
      instants = now : [i | b <- breaks d, i <- [instant b, instant b + 1], i >= now]
        ++ [now + k * day `div` 2 | k <- [1 .. 20]]
      -- An open todo is done as far as its decay reads, also after the deadline.
      asItReads = case (d, M.lookup n (works twice)) of
        (Term Decay {}, Just (Waiting _)) -> map (snd &. Just) (answers twice) === map (meaning nothingBound d) instants
        _ -> property True
  in linking both == linking once ==> answers twice === answers alone
       .&&. priceOf 0.5 twice now n n === priceOf 0.5 alone now n n
       .&&. asItReads
  where
    writtenAt = \case Writes _ e -> e.at; Defines _ word -> word.at

-- | A goal reads no less where more of one of its todos is done.
doneRaises :: Property
doneRaises = forAllBlind script \s -> forAll (elements days) \k -> forAll (choose (0, 1)) \more ->
  let t = s.asked + k * day
      plan = goals limitByDefault M.empty (graph s) (Moment s.asked everything)
      further o a = o { progressing = M.insert a (Waiting [Falls t (Just . raised)]) o.progressing }
        where raised i = let f = fulfilled o s.asked M.empty a i in f + (1 - f) * toRational (more :: Double)
  in conjoin
       [ counterexample (show (goal, a)) (readBy o `atMostAs` readBy (further o a))
       | (goal, Goal _ costs) <- M.toList (facts plan)
       , let o = objective plan goal
             readBy o' = level o' s.asked M.empty goal t
       , a <- M.keys costs, Just (Waiting _) <- [M.lookup a (works plan)] ]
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
