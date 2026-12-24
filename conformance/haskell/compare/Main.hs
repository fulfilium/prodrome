-- | The comparison of this program with the command line of the library, on
-- random stores.
--
-- Usage: prodrome-compare <prodrome> <directory> <first seed> <count>
--
-- It checks the laws of 'Laws' first. Then each seed gives one store, and the
-- program prints the smallest store that it finds for each answer that differs,
-- where no entry of DIFFERENCES.md explains the difference. Last, it checks that
-- each entry with a seed still shows at that seed.
module Main (main) where

import Control.Concurrent
import Control.Monad
import Data.List (intercalate, sortOn)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8
import GHC.IO.Encoding (setLocaleEncoding, utf8)
import System.Environment
import System.Exit
import System.FilePath ((</>))
import Test.QuickCheck.Gen (unGen)
import Test.QuickCheck.Random (mkQCGen)

import Compare
import Flow
import Form (printed)
import Generate (script)
import Hex
import Known (seeds)
import Laws (laws)
import Object (object)
import Script
import Smaller (shrunk)

type Seed = Int

main :: IO ()
main = do
  setLocaleEncoding utf8
  [prodrome, directory, first, count] <- getArgs
  lawful <- laws (read first)
  let range = take (read count) [read first ..]
      differs seed = against prodrome (directory </> show seed)
  found <- spread 4 [(,) seed <$> differs seed (storeOf seed) | seed <- range]
  let new = unexplained found
  forM_ (sortOn (snd &. minimum) (M.toList new)) \(what, at) ->
    smallest what at =<< shrunk (differs (minimum at) &. fmap (filter (isNew what))) (storeOf (minimum at))
  putStrLn (summary range new found)
  gone <- filterM (\(n, seed) -> notElem n . concatMap explained <$> differs seed (storeOf seed)) seeds
  forM_ gone \(n, seed) ->
    putStrLn ("entry " ++ show n ++ " of DIFFERENCES.md does not show at seed " ++ show seed)
  unless (lawful && M.null new && null gone) exitFailure

storeOf :: Seed -> Script
storeOf seed = unGen script (mkQCGen seed) 30

-- | The answers that differ where no entry explains it, each with the seed of
-- each difference.
unexplained :: [(Seed, [Difference])] -> M.Map Text [Seed]
unexplained found = M.fromListWith (++)
  [(answer d, [seed]) | (seed, ds) <- found, d <- ds, null (explained d)]

isNew :: Text -> Difference -> Bool
isNew what d = answer d == what && null (explained d)

-- | Print the smallest script whose answer differs, with its objects.
smallest :: Text -> [Seed] -> (Script, [Difference]) -> IO ()
smallest what at (small, ds) = do
  putStrLn $ concat
    [ "\n== ", T.unpack what, ": ", show (length at), " differences, the first at seed "
    , show (minimum at) ]
  mapM_ print small.acts
  putStrLn $ intercalate ", " $
    ("asked at " ++ show small.asked) : ["bob untrusted" | small.doubted] ++ map show small.damage
  forM_ (M.toList (graph small)) \(name, o) ->
    Utf8.putStrLn (T.take 8 (digits name) <> "  " <> printed object o)
  Utf8.putStrLn (T.unlines (map both ds))

summary :: [Seed] -> M.Map Text [Seed] -> [(Seed, [Difference])] -> String
summary range new found = concat
  [ show (length range), " stores from seed ", show (minimum range), ": "
  , show (M.size new), " answers differ, and "
  , show (length [() | (_, ds) <- found, any (explained &. not . null) ds]), " stores show an entry of DIFFERENCES.md" ]

-- | The answers of some actions, with a number of them at a time.
spread :: Int -> [IO a] -> IO [a]
spread n actions = do
  places <- newQSem n
  waits <- forM actions \act -> do
    waitQSem places
    done <- newEmptyMVar
    _ <- forkIO ((act >>= putMVar done) >> signalQSem places)
    pure done
  mapM takeMVar waits
