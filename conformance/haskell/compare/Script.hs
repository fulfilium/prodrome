-- | A script is what two writers do: each writes, reads the objects of the
-- other, or attests its store. Its meaning is a graph, so each graph that it
-- gives is one that writers can make.
module Script
  ( Script (..), Act (..), Write (..), Side (..), Damage (..), graph, files, pathOf, genesisOf, universe, geneses
  ) where

import Data.ByteString (ByteString)
import qualified Data.ByteString as B
import qualified Data.Map as M
import Data.Maybe (maybeToList)
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)

import Dag
import Definition
import Event
import Form
import Hex
import Literal
import Object
import Store
import Todo (todos)
import Union

data Script = Script
  { acts :: [Act]
  , asked :: Time            -- ^ the instant of the questions
  , doubted :: Bool          -- ^ whether the reader refuses the claims of @bob@
  , damage :: [Damage]
  } deriving (Eq, Show)

data Act
  = Say Side Write
  | Meet Side                -- ^ the writer reads what the other holds
  | Attest Side
  deriving (Eq, Show)

-- | The two writers.
data Side = There | Here deriving (Eq, Show, Enum, Bounded)

-- | A write to one of the two prodromes.
data Write
  = Writes Int Event
  | Defines Int Defined
  deriving (Eq, Show)

-- | What befalls the files of a store. A number chooses a file.
data Damage = Lost Int | Changed Int | Torn Int | Stray deriving (Eq, Show)

-- * The two prodromes

genesisOf :: Int -> Object
genesisOf n = Is (Genesis ("p" <> number) (Hex (T.justifyRight 32 '0' number)))
  where number = T.pack (show n)

-- | The todos of each prodrome.
universe :: Int -> [Text]
universe = \case
  0 -> ["a", "b", "c", "d"]
  _ -> ["x", "y"]

-- | The names of the geneses that a store holds.
geneses :: Dag -> [Name]
geneses dag = [g | n <- [0, 1], let g = nameOf (genesisOf n), M.member g dag]

-- * The graph

-- | The union of what the two writers hold at the end. A write that the store
-- refuses adds nothing.
graph :: Script -> Dag
graph s = uncurry M.union (foldl step (start, start) s.acts)
  where
    start = M.fromList [(nameOf o, o) | n <- 0 : [1 | writesToSecond], let o = genesisOf n]
    writesToSecond = or [home w == 1 | Say _ w <- s.acts]
    home = \case
      Writes n _ -> n
      Defines n _ -> n

    step held = \case
      Say side w -> on side (does (says w)) held
      Attest side -> on side (does (snapshot (nameOf (genesisOf 0)))) held
      Meet side -> on side (const (uncurry M.union held)) held
    says = \case
      Writes n e -> append todos (nameOf (genesisOf n)) e
      Defines n d -> append definitions (nameOf (genesisOf n)) d

    does write' dag = either (const dag) id (wrote dag write')
    on side f (here, there) = case side of
      Here -> (f here, there)
      There -> (here, f there)

-- * The files

pathOf :: Name -> Text
pathOf name = "objects/" <> digits name <> ".py"

-- | The files of the store after each damage.
files :: Script -> [(Text, ByteString)]
files s = foldl harm whole s.damage
  where
    whole = [(pathOf name, encodeUtf8 (printed object o)) | (name, o) <- M.toList (graph s)]
    harm held = \case
      Lost n -> change n (const Nothing) held
      Changed n -> change n (Just . (<> "\n")) held
      Torn n -> change n (Just . B.dropEnd 1) held
      Stray -> (stray, "") : filter ((/= stray) . fst) held
    stray = "objects/stray.txt"

    change _ _ [] = []
    change n f held = before ++ [(path, b) | (path, bytes) <- take 1 rest, b <- maybeToList (f bytes)] ++ drop 1 rest
      where (before, rest) = splitAt (n `mod` length held) held
