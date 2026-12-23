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
import Env
import Fold (Moment (..))
import Form hiding (instant)
import Generate
import Join
import Literal
import Meaning
import Object (nameOf)
import Series
import Standing (everything)
import Term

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
  ]
  where
    check' (name, law) = do
      result <- quickCheckWithResult stdArgs { replay = Just (mkQCGen seed, 0), maxSuccess = 500, chatty = False } law
      putStrLn (name ++ ": " ++ (if isSuccess result then show (numTests result) ++ " cases" else output result))
      pure (isSuccess result)
    aTerm :: Testable p => (Closed -> p) -> Property
    aTerm = forAllShow closed (show . printed form)
    times :: Testable p => Closed -> (Time -> p) -> Property
    times t = forAll (oneof (instantIn : [elements (concat [[i - 1, i, i + 1] | b <- breaks t, let i = instant b]) | not (null (breaks t))]))
    close a b = isJust a == isJust b && and ((\x y -> abs (x - y) <= 1e-9) <$> a <*> b)
