-- | A run of the command line over a store in a directory.
module Command (Prodrome, Answer (..), Ask, asking, objectsIn) where

import Data.List (sort)
import Data.Text (Text)
import qualified Data.Text as T
import System.Directory (listDirectory)
import System.Exit (ExitCode (..))
import System.FilePath ((</>))
import System.Process

import Flow

-- | The path of the command line.
type Prodrome = FilePath

data Answer = Answer { code :: Int, out :: Text, err :: Text }

type Ask = [String] -> IO Answer

-- | The command line over a store, for the actor @ada@.
asking :: Prodrome -> FilePath -> Bool -> Ask
asking prodrome directory doubted args =
  readCreateProcessWithExitCode command "" &> \(exit, out, err) ->
    Answer (number exit) (T.pack out) (T.pack err)
  where
    command = (proc prodrome (args ++ ["--store", directory] ++ doubts)) { env = Just [("PRODROME_ACTOR", "ada")] }
    doubts = if doubted then ["--untrusted", "bob"] else []
    number = \case
      ExitSuccess -> 0
      ExitFailure n -> n

-- | The names of the objects that a store holds.
objectsIn :: FilePath -> IO [Text]
objectsIn directory = listDirectory (directory </> "objects") &> map (T.pack &. T.dropEnd 3) &. sort
