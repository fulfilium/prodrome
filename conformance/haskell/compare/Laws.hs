-- | Laws of SPEC §9 that this program can break, that no vector file states, and
-- that the command line does not show.
module Laws (laws) where

import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Maybe (isJust)
import Test.QuickCheck
import Test.QuickCheck.Random (mkQCGen)

import Body (limitByDefault)
import Chain (compile, normalize)
import Definition
import Env
import Event
import Fold (Moment (..), sideOf)
import Form hiding (instant)
import Generate
import Goals
import Join
import Literal
import Meaning
import Object (nameOf)
import Plan hiding (share)
import Series
import Standing (everything)
import Term
import Todo (effectsOf, todos)

-- | Whether each law holds on cases drawn from a seed.
laws :: Int -> IO Bool
laws seed = and <$> mapM check'
  [ ("law 13: compiling a term keeps its meaning", property $ aTerm $ \t -> forAllBlind world $ \env -> times t $ \now ->
      close (meaning nothingBound (compile env t) now) (meaning env t now))
  , ("the normal form keeps the meaning", property $ aTerm $ \t -> forAllBlind world $ \env -> times t $ \now ->
      close (meaning env (normalize t) now) (meaning env t now))
  , ("the normal form of a normal form is itself", property $ aTerm $ \t -> normalize (normalize t) == normalize t)
  , ("a term is the parse of its print", property $ aTerm $ \t -> parsed term (printed form t) == Right t)
  , ("law 18: Absent is the identity of Conj", property $ aTerm $ \t -> forAllBlind world $ \env -> times t $ \now ->
      close (meaning env (Term (Conj [t, absent] (-4))) now) (meaning env (Term (Conj [t] (-4))) now))
  , ("law 26: Least is a semilattice", property $ aTerm $ \a -> aTerm $ \b -> aTerm $ \c -> forAllBlind world $ \env -> times a $ \now ->
      let least = (\t -> meaning env t now) . Term . Least
      in least (a :| [b]) == least (b :| [a]) && least (a :| [a]) == least (a :| []) && least (a :| [absent]) == least (a :| [])
           && least (Term (Least (a :| [b])) :| [c]) == least (a :| [b, c]))
  , ("the next change is the first one", property $ aTerm $ \t -> exact t ==> times t $ \now -> forAll (elements [Down, Nearest, Up]) $ \how ->
      let see = observe (Observation 100 how) . meaning nothingBound t
          same = all (\i -> see i == see now)
      in case nextChange (Observation 100 how) t now of
           ChangesAt i -> i > now && see i /= see now && same [now + (i - now) * k `div` 40 | k <- [0 .. 39]] && same [i - 1]
           Never -> same [now + k * 6 * hour | k <- [0 .. 400]]
           Bounded -> False)
  , ("law 136: the order of the addresses does not show", mapSize (min 20) $ property $ forAllBlind script $ \s -> forAllBlind script $ \s' ->
      let known = [Address Nothing (graph s), Address (Just (nameOf (genesisOf 1))) (graph s'), Address Nothing (graph s')]
          rows addresses = joinedRows limitByDefault M.empty addresses (Moment (asked s) everything)
      in forAllBlind (shuffle known) $ \other -> rows other == rows known)
  , ("a plan reads the deadline of the spec in force", mapSize (min 20) $ property $ forAllBlind script $ \s ->
      forAll (elements (universe 0)) $ \x -> aSpec $ \before -> aSpec $ \d -> forAll instantIn $ \then' -> forAll (choose (0, 9 * day)) $ \later ->
        let last' = maximum (then' : [instantOf w | Say _ w <- acts s]) + 1
            now = last' + later
            n = (nameOf (genesisOf 0), x)
            write t f = Say True (Writes 0 (about x t "ada" (SpecRevised (asTerm f))))
            holding fs = graph s { acts = acts s ++ Meet True : fs }
            moment = Moment now everything
            plan = goals limitByDefault M.empty
            once = holding [write last' d]
            twice = plan (holding [write then' before, write last' d]) moment
            course' gs = [answer (course f) t | Just f <- [M.lookup n (facts gs)], t <- now : breaksAfter now d ++ [now + k * day `div` 2 | k <- [1 .. 20]]]
            does gs = map effects <$> M.lookup n (works gs)
            -- Whether the spec is the whole function of the todo: it has no sub-todos.
            whole = null [() | Say _ (Writes _ About {todo = y, payload = Is record}) <- acts s, y == x, _ <- (record :: Authored Term).subtodos.given]
            idle = all (null . targets) (effectsOf (sideOf todos once) moment n)
        in course' twice === course' (plan once moment) .&&. counterexample "the effects differ" (does twice == does (plan once moment)) .&&. case d of
             Term (Decay {endDate = ends}) | ends < now, whole, Just (Situation c (Just _)) <- M.lookup n (facts twice) ->
               answer c now === Missed (meaning nothingBound d ends) .&&. counterexample "the price is not 1" (not idle || maybe True (== 1) (priceOf 0.5 twice now n n))
             _ -> property True)
  , ("no miss raises the reading of a goal", mapSize (min 20) $ property $ forAllBlind script $ \s -> forAll (elements days) $ \k ->
      let now = asked s
          t = now + k * day
          gs = goals limitByDefault M.empty (graph s) (Moment now everything)
          at' o = tree o (level o now M.empty (\_ _ -> 1)) t
          -- The action where its deadline comes after the instant that is read.
          spared act = case (doing act, effects act) of
            (DoneAt _, _) -> Nothing
            (_, Due ends ms) | ends < t -> Just (Action (Due (t + 1) ms) (doing act))
            _ -> Nothing
      in conjoin [ counterexample (show (top, a, missed, other)) (isJust missed == isJust other && and ((\x y -> x <= y + 1e-9) <$> missed <*> other))
                 | top <- M.keys (facts gs) ++ M.keys (groups gs), let o = objective gs top
                 , (a, act) <- M.toList (actions o), Just act' <- [spared act]
                 , let missed = at' o; other = at' o { actions = M.insert a act' (actions o) } ])
  ]
  where
    check' (name, law) = do
      result <- quickCheckWithResult stdArgs { replay = Just (mkQCGen seed, 0), maxSuccess = 500, chatty = False } law
      putStrLn (name ++ ": " ++ (if isSuccess result then show (numTests result) ++ " cases" else output result))
      pure (isSuccess result)
    -- A decay, or any closed term.
    aSpec :: Testable p => (Closed -> p) -> Property
    aSpec = forAllShow (oneof [(\from to' ends lead -> Term (Decay from to' ends (LeadUp lead) Nothing)) <$> (min 0.98 <$> share) <*> share <*> instantIn <*> spanIn, closed]) (show . printed form)
    instantOf = \case Writes _ (About _ t _ _ _) -> t; Defines _ (Defined _ t _ _ _) -> t
    breaksAfter now d = [i | b <- breaks d, i <- [instant b, instant b + 1], i >= now]
    aTerm :: Testable p => (Closed -> p) -> Property
    aTerm = forAllShow closed (show . printed form)
    times :: Testable p => Closed -> (Time -> p) -> Property
    times t = forAll (oneof (instantIn : [elements (concat [[i - 1, i, i + 1] | b <- breaks t, let i = instant b]) | not (null (breaks t))]))
    close a b = isJust a == isJust b && and ((\x y -> abs (x - y) <= 1e-9) <$> a <*> b)
