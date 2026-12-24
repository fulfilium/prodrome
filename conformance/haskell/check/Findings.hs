{-# LANGUAGE NoFieldSelectors #-}
-- | @finding.py@: stores that are broken in one way each.
module Findings (findings) where

import Data.List (sort)
import qualified Data.Map as M
import Data.Text (Text)
import Data.Text.Encoding (encodeUtf8)
import GHC.Generics (Generic)

import Declared
import Flow
import Form
import Hex
import Literal
import Standing
import Vector
import qualified Verify as V

data Findings = Findings { schema :: Text, untrusted :: [Text], cases :: [FindingCase] }
  deriving (Generic, Written)

data FindingCase = FindingCase
  { why :: Text, _kind :: Text, check :: Text, files :: [File], findings :: [Found] }
  deriving (Generic, Written)

data File
  = Directory { path :: Text }
  | File { path :: Text, text :: Text }
  | Bytes { path :: Text, hex :: Text }
  deriving (Generic, Written)

data Found = Found { short :: Text, says :: Maybe Text } deriving (Eq, Ord, Show, Generic, Written)

findings :: Literal -> Check
findings = rows @Findings "finding.py" \file -> check "schema" (admit file.schema) \s ->
  file.cases & concatMap \c ->
    let files = M.fromList (map entry c.files)
        found = case c.check of
          "prints" -> V.verifyPrints files
          _ -> V.verify (declared s) (reference file.untrusted) files
    in expect c.why (sort c.findings) (sort [Found (V.short f) f.says | f <- found])

entry :: File -> (Text, V.Entry)
entry = \case
  Directory path -> (path, V.Directory)
  File path text -> (path, V.Bytes (encodeUtf8 text))
  Bytes path hex -> (path, V.Bytes (bytesOf (Hex hex)))
