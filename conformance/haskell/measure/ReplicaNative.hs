-- | @prodrome-again FILE INSTANT@: a replica takes every print of the file but
-- the last and is asked for its list, then takes the last print and is asked
-- again. The second answer goes to standard output. Standard error holds the
-- milliseconds of each question, from the text of its prints in memory to its
-- whole answer.
module Main (main) where

import Data.Text (Text)
import qualified Data.Text as T
import qualified Data.Text.IO as T
import GHC.Clock (getMonotonicTimeNSec)
import System.Environment (getArgs)
import System.Exit (die)
import System.IO (hPutStrLn, stderr)

import Replica

main :: IO ()
main = do
  (file, at) <- getArgs >>= \case
    [file, at] -> pure (file, T.pack at)
    _ -> die "prodrome-again FILE INSTANT"
  (before, next) <- T.breakOnEnd "\n" . T.stripEnd <$> T.readFile file
  (first, _, replica) <- timed at before empty
  (again, out, _) <- timed at next replica
  T.putStr out
  hPutStrLn stderr (unwords (map show [first, again]))

timed :: Text -> Text -> Replica -> IO (Double, Text, Replica)
timed at prints replica = do
  start <- T.length prints `seq` getMonotonicTimeNSec
  (out, replica') <- either (die . T.unpack) pure (asked at prints replica)
  end <- T.length out `seq` getMonotonicTimeNSec
  pure (fromIntegral (end - start) / 1e6, out, replica')
