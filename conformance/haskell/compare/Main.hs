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
import Data.List (sortOn)
import qualified Data.Map as M
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8
import GHC.IO.Encoding (setLocaleEncoding, utf8)
import System.Environment
import System.Exit
import Test.QuickCheck.Gen (unGen)
import Test.QuickCheck.Random (mkQCGen)

import Compare
import Form (printed)
import Generate
import Laws (laws)
import Object (object)

main :: IO ()
main = do
  setLocaleEncoding utf8
  [prodrome, directory, first, count] <- getArgs
  lawful <- laws (read first)
  let range = [read first .. read first + read count - 1] :: [Int]
      storeOf seed = unGen script (mkQCGen seed) 30
      differs seed = against prodrome (directory ++ "/" ++ show seed)
      new = filter (null . explained)
  found <- spread 4 [(,) seed <$> differs seed (storeOf seed) | seed <- range]
  let firsts = M.fromListWith (\_ old -> old) [(answer d, seed) | (seed, ds) <- found, d <- new ds]
      counts = M.fromListWith (+) [(answer d, 1 :: Int) | (_, ds) <- found, d <- new ds]
  forM_ (sortOn snd (M.toList firsts)) $ \(what, seed) -> do
    (small, d) <- shrunk (fmap (filter ((== what) . answer) . new) . differs seed) (storeOf seed)
    putStrLn ("\n== " ++ T.unpack what ++ ": " ++ show (counts M.! what) ++ " differences, the first at seed " ++ show seed)
    mapM_ print (acts small)
    putStrLn ("asked at " ++ show (asked small) ++ (if doubted small then ", bob untrusted" else "") ++ concatMap ((", " ++) . show) (damage small))
    forM_ (M.toList (graph small)) (\(name, o) -> Utf8.putStrLn (T.take 8 name <> "  " <> printed object o))
    Utf8.putStrLn (T.unlines (map both d))
  putStrLn (show (length range) ++ " stores from seed " ++ first ++ ": " ++ show (M.size firsts) ++ " answers differ, and "
    ++ show (length [() | (_, ds) <- found, any (not . null . explained) ds]) ++ " stores show an entry of DIFFERENCES.md")
  gone <- filterM (\(n, seed) -> notElem n . concatMap explained <$> differs seed (storeOf seed)) seeds
  forM_ gone (\(n, seed) -> putStrLn ("entry " ++ show n ++ " of DIFFERENCES.md does not show at seed " ++ show seed))
  unless (lawful && M.null firsts && null gone) exitFailure

-- | The least script on a path of smaller ones that all differ.
shrunk :: (Script -> IO [Difference]) -> Script -> IO (Script, [Difference])
shrunk differs s = differs s >>= go s
  where
    go s' d = step (smaller s')
      where step = \case
              [] -> pure (s', d)
              c : cs -> differs c >>= \d' -> if null d' then step cs else go c d'

-- | The answers of some actions, with a number of them at a time.
spread :: Int -> [IO a] -> IO [a]
spread n actions = do
  places <- newQSem n
  waits <- forM actions $ \act -> do
    waitQSem places
    done <- newEmptyMVar
    _ <- forkIO ((act >>= putMVar done) >> signalQSem places)
    pure done
  mapM takeMVar waits
