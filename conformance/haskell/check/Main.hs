-- | The checker: it reads each vector file of @conformance/@ and compares each
-- row with what the definitions of @src/@ give.
--
-- > prodrome-conformance <the directory conformance/>
module Main (main) where

import Control.Monad (forM, unless)
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8
import System.Environment (getArgs)
import System.Exit (exitFailure)
import System.FilePath ((</>))

import Hashes
import Literal
import Dags
import Folds
import Vector

-- | Each vector file, and its check.
files :: [(FilePath, Literal -> Check)]
files =
  [ ("hash.py", hashes)
  , ("dag.py", dags)
  , ("folds.py", folds)
  , ("effects.py", effectsFile)
  , ("entries.py", entriesFile)
  ]

main :: IO ()
main = getArgs >>= \case
  [directory] -> do
    unless (printableDigest == "b428bdfd5ffc52d306a2642112ab0f61bfd99eabef85e4d1a4f37ede2cc48595") $
      fail "the compiler's Unicode data does not give the printable set of SPEC §2"
    bad <- forM files $ \(path, run) -> do
      outcomes <- either (\why -> check (T.pack path) (Left why) id) run <$> load (directory </> path)
      let failures = failing outcomes
      Utf8.putStrLn (T.pack (path ++ ": " ++ show (length outcomes) ++ " comparisons, " ++ show (length failures) ++ " differ"))
      mapM_ (\(at, why) -> Utf8.putStrLn ("  " <> at <> "\n      the file has " <> why)) (take 12 failures)
      pure (length failures)
    unless (sum bad == 0) exitFailure
  _ -> fail "usage: prodrome-conformance <the directory conformance/>"
