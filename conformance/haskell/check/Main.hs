-- | The checker: it reads each vector file of @conformance/@ and compares each
-- row with what the definitions of @src/@ give.
--
-- > prodrome-conformance <the directory conformance/> [<file> ...]
--
-- With names of files, it checks these files alone.
module Main (main) where

import Control.Monad (forM, unless)
import Data.List (partition)
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8
import System.Environment (getArgs)
import System.Exit (exitFailure)
import System.FilePath (takeExtension, (</>))

import Hashes
import Literal
import Bodies
import Changes
import Dags
import Ed25519 (verifies)
import Object (asHex)
import Declareds
import Findings
import Folds
import Husks
import Json (json, termJson)
import Links
import Readme (examples)
import Terms
import Views
import Windows (furthest)
import Vector

-- | Each vector file, and its check. The stores of @change.py@ start from those
-- of @dag.py@.
files :: Either Why Literal -> [(FilePath, Literal -> Check)]
files dagFile =
  [ ("hash.py", hashes)
  , ("dag.py", dags)
  , ("change.py", \file -> check "dag.py" dagFile (`changes` file))
  , ("husk.py", huskFile)
  , ("folds.py", folds)
  , ("effects.py", effectsFile)
  , ("entries.py", entriesFile)
  , ("declared_term.py", declaredTerms)
  , ("finding.py", findings)
  , ("fpl.py", fpl)
  , ("absent/fpl.py", fpl)
  , ("axis.py", axisFile)
  , ("recur.py", recurs)
  , ("bodies.py", bodiesFile)
  , ("link.py", linkFile)
  , ("loops.py", loopsFile)
  , ("snapshot.py", snapshotFile)
  , ("define.py", defineFile)
  , ("view/bassel-untrusted.py", viewFile)
  , ("view/triage-untrusted.py", viewFile)
  , ("absent/view.py", viewFile)
  , ("../wasm/conformance/term-json.json", termJson)
  , ("series.py", seriesFile)
  , ("absent/series.py", seriesFile)
  ]

-- | The rows that disagree with this program. @DIFFERENCES.md@ says for each
-- one why this program keeps its answer. A listed row that agrees is a failure
-- too, so the list stays exact.
disagreements :: [(FilePath, [T.Text])]
disagreements =
  [ ("absent/view.py", [ T.concat ["a view: 27: 27 at datetime(", at, "), beta: ", field]
                       | at <- ["2026, 10, 11, 21, 40, 49", "2026, 10, 9, 16, 30, 51", "2029, 12, 14, 0, 0, 0"], field <- ["value", "spec"] ]) ]

main :: IO ()
main = getArgs >>= \case
  directory : chosen -> do
    unless (printableDigest == "b428bdfd5ffc52d306a2642112ab0f61bfd99eabef85e4d1a4f37ede2cc48595") $
      fail "the compiler's Unicode data does not give the printable set of SPEC §2"
    unless signs $ fail "Ed25519 does not verify the first test of RFC 8032, section 7.1"
    unless (null (failing examples)) $ fail ("the prices of README.md differ: " ++ show (failing examples))
    putStrLn ("README.md: " ++ show (length examples) ++ " lists of prices agree")
    dagFile <- load parse (directory </> "dag.py")
    bad <- forM [f | f <- files dagFile, null chosen || fst f `elem` chosen] $ \(path, run) -> do
      outcomes <- either (\why -> check (T.pack path) (Left why) id) (\file -> run file ++ prints file) <$> load (if takeExtension path == ".json" then json else parse) (directory </> path)
      let listed = concat (lookup path disagreements)
          (known, new) = partition ((`elem` listed) . fst) (failing outcomes)
          failures = new ++ [(at, "agrees, and the list of disagreements holds it") | at <- listed, at `notElem` map fst known]
      Utf8.putStrLn (T.pack (path ++ ": " ++ show (length outcomes) ++ " comparisons, " ++ show (length failures) ++ " differ"
        ++ concat [", and " ++ show (length known) ++ " differ as DIFFERENCES.md lists" | not (null known)]))
      mapM_ (\(at, why) -> Utf8.putStrLn ("  " <> at <> "\n      the file " <> why)) (take 12 failures)
      pure (length failures)
    load parse (directory </> "fpl.py") >>= either (fail . T.unpack) (Utf8.putStrLn . ("Within: " <>)) . (>>= furthest)
    unless (sum bad == 0) exitFailure
  _ -> fail "usage: prodrome-conformance <the directory conformance/>"

-- | The first test of RFC 8032, section 7.1: a signature of the empty message.
signs :: Bool
signs = verifies (asHex "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a") "" $ asHex
  "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b"
