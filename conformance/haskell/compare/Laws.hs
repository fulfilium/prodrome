-- | Laws of SPEC §9 that this program can break, that no vector file states, and
-- that the command line does not show.
module Laws (laws) where

import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Maybe (isJust)
import qualified Data.Text as T
import Test.QuickCheck
import Test.QuickCheck.Random (mkQCGen)

import Body (limitByDefault)
import Chain (compile, normalize)
import Env
import Flow
import Fold (Moment (..))
import Form hiding (instant)
import Generate
import Join
import Literal
import Meaning
import Object (nameOf)
import Script
import Series
import Standing (everything)
import Term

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

-- * How a law is stated

-- | Two readings of a term mean the same, in every environment and at every
-- instant.
agrees :: (Closed -> Closed) -> (Closed -> Closed) -> Property
agrees f g = everywhere \t env now -> meaning env (f t) now `close` meaning env (g t) now

everywhere :: (Closed -> Env -> Time -> Bool) -> Property
everywhere law = aTerm \t -> forAllBlind world \env -> times t \now -> law t env now

aTerm :: Testable p => (Closed -> p) -> Property
aTerm = forAllShow closed (printed form &. T.unpack)

-- | An instant of any kind, or one at or beside a break of the term.
times :: Testable p => Closed -> (Time -> p) -> Property
times t = forAll (oneof (instantIn : [elements near | not (null near)]))
  where near = [i | b <- breaks t, i <- [instant b - 1, instant b, instant b + 1]]

close :: Value -> Value -> Bool
close a b = isJust a == isJust b && and ((\x y -> abs (x - y) <= 1e-9) <$> a <*> b)
