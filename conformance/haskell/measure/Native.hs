-- | @prodrome-questions QUESTION FILE INSTANT [TODO]@: the answer on standard
-- output, and on standard error the milliseconds from the text of the store in
-- memory to the whole answer.
module Main (main) where

import qualified Data.Text as T
import qualified Data.Text.IO as T
import GHC.Clock (getMonotonicTimeNSec)
import System.Environment (getArgs)
import System.Exit (die)
import System.IO (hPrint, stderr)

import Answers

main :: IO ()
main = do
  (question, file, at) <- getArgs >>= \case
    ["list", file, at] -> pure (List, file, at)
    ["hashes", file, at] -> pure (Hashes, file, at)
    ["series", file, at, todo] -> pure (SeriesOf (T.pack todo), file, at)
    _ -> die "prodrome-questions list|hashes|series FILE INSTANT [TODO]"
  store <- T.readFile file
  start <- T.length store `seq` getMonotonicTimeNSec
  out <- either (die . T.unpack) pure (answer question (T.pack at) store)
  end <- T.length out `seq` getMonotonicTimeNSec
  T.putStr out
  hPrint stderr (fromIntegral (end - start) / 1e6 :: Double)
