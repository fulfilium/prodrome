-- | The checker: it reads each vector file of @conformance/@ and compares each
-- row with what the definitions of @src/@ give.
--
-- > prodrome-conformance <the directory conformance/> [<file> ...]
--
-- With names of files, it checks these files alone.
module Main (main) where

import Control.Monad (forM, unless)
import Data.List (partition)
import Data.Text (Text)
import qualified Data.Text as T
import qualified Data.Text.IO.Utf8 as Utf8
import System.Environment (getArgs)
import System.Exit (exitFailure)
import System.FilePath (takeExtension, (</>))

import Bodies
import Book (examples)
import Changes
import Dags (dags)
import Declareds
import Ed25519 (verifies)
import Findings
import Flow
import Folds
import Hashes
import Hex
import Husks
import Json (json, termJson)
import Links
import Literal
import Terms
import Vector
import Views
import Windows (furthest)

-- | Each vector file, and its check. The stores of @change.py@ start from those
-- of @dag.py@.
files :: Either Why Literal -> [(FilePath, Literal -> Check)]
files dagFile =
  [ ("hash.py", hashes)
  , ("dag.py", dags)
  , ("change.py", \file -> check "dag.py" dagFile (`changes` file))
  , ("husk.py", husks)
  , ("folds.py", folds)
  , ("effects.py", answers "effects.py")
  , ("entries.py", answers "entries.py")
  , ("declared_term.py", declaredTerms)
  , ("finding.py", findings)
  , ("fpl.py", fpl)
  , ("absent/fpl.py", fpl)
  , ("axis.py", axis)
  , ("recur.py", recurs)
  , ("bodies.py", expansions)
  , ("link.py", links)
  , ("loops.py", loops)
  , ("snapshot.py", snapshots)
  , ("define.py", defines)
  , ("view/bassel-untrusted.py", views)
  , ("view/triage-untrusted.py", views)
  , ("absent/view.py", views)
  , ("../wasm/conformance/term-json.json", termJson)
  , ("series.py", knots)
  , ("absent/series.py", knots)
  ]

-- | The rows that disagree with this program. @DIFFERENCES.md@ says for each
-- one why this program keeps its answer. A listed row that agrees is a failure
-- too, so the list stays exact.
disagreements :: [(FilePath, [Text])]
disagreements =
  [ ( "absent/view.py"
    , [ T.concat ["a view: 27: 27 at datetime(", at, "), beta: ", field]
      | at <- ["2026, 10, 11, 21, 40, 49", "2026, 10, 9, 16, 30, 51", "2029, 12, 14, 0, 0, 0"]
      , field <- ["value", "spec"] ] )
  ]

main :: IO ()
main = getArgs >>= \case
  directory : chosen -> do
    unless (sha256 printableRanges == ranges) $
      fail "the compiler's Unicode data does not give the printable set of SPEC §2"
    unless signs $ fail "Ed25519 does not verify the first test of RFC 8032, section 7.1"
    unless (null (failing examples)) $
      fail ("the lists of docs/book differ: " ++ show (failing examples))
    putStrLn ("docs/book: " ++ show (length examples) ++ " lists agree")
    dagFile <- load (directory </> "dag.py")
    bad <- forM [f | f <- files dagFile, null chosen || fst f `elem` chosen] \(path, run) -> do
      file <- load (directory </> path)
      let unread why = check (T.pack path) (Left why) id
      report path (either unread (\x -> run x ++ prints x) file)
    load (directory </> "fpl.py")
      >>= either (fail . T.unpack) (Utf8.putStrLn . ("Within: " <>)) . (>>= furthest)
    unless (sum bad == 0) exitFailure
  _ -> fail "usage: prodrome-conformance <the directory conformance/>"

load :: FilePath -> IO (Either Why Literal)
load path = reader <$> Utf8.readFile path
  where reader = if takeExtension path == ".json" then json else parse

-- | Print what a file gives, and count what differs.
report :: FilePath -> Check -> IO Int
report path outcomes = do
  Utf8.putStrLn $ T.concat
    [ T.pack path, ": ", count outcomes, " comparisons, ", count failures, " differ"
    , if null known then "" else T.concat [", and ", count known, " differ as DIFFERENCES.md lists"] ]
  mapM_ (\(at, why) -> Utf8.putStrLn (T.concat ["  ", at, "\n      the file ", why])) (take 12 failures)
  pure (length failures)
  where
    listed = concat (lookup path disagreements)
    (known, new) = partition (fst &. (`elem` listed)) (failing outcomes)
    failures = new ++ [(at, "agrees, and the list of disagreements holds it") | at <- gone]
    gone = filter (`notElem` map fst known) listed
    count :: [a] -> Text
    count = length &. show &. T.pack

-- | The digest of the ranges of the printable characters of SPEC §2.
ranges :: Hex 64
ranges = Hex "b428bdfd5ffc52d306a2642112ab0f61bfd99eabef85e4d1a4f37ede2cc48595"

-- | The first test of RFC 8032, section 7.1: a signature of the empty message.
signs :: Bool
signs = verifies (bytesOf key) "" (bytesOf signature)
  where
    key = Hex "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a" :: Hex 64
    signature = Hex (
      "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e06522490155"
      <> "5fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b") :: Hex 128
