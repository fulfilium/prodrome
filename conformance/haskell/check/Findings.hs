-- | @finding.py@: stores that are broken in one way each.
module Findings (findings) where

import Data.List (sort)
import qualified Data.Map as M

import Declared
import Literal
import Object (asHex)
import Standing
import Vector
import Verify
import Data.Text.Encoding (encodeUtf8)

findings :: Literal -> Check
findings = \file -> check "finding.py" (row "Findings" cases file) concat
  where
    cases = do
      s <- get "schema" (\x -> str x >>= admit)
      untrusted <- get "untrusted" (listOf str)
      get "cases" (listOf (oneCase (declared s) (reference untrusted)))
    oneCase s policy = row "FindingCase" $ do
      why <- get "why" str
      _ <- get "kind" str
      how <- get "check" str
      files <- M.fromList <$> get "files" (listOf entry)
      wanted <- get "findings" (listOf (row "Found" ((,) <$> get "short" str <*> get "says" (optional str))))
      let found = if how == "prints" then verifyPrints files else verify s policy files
      pure $ expect why (sort wanted) (sort [(short f, says f) | f <- found])
    entry x = case x of
      Apply "Directory" _ -> row "Directory" (flip (,) Directory <$> get "path" str) x
      Apply "File" _ -> row "File" ((,) <$> get "path" str <*> (Bytes . encodeUtf8 <$> get "text" str)) x
      _ -> row "Bytes" ((,) <$> get "path" str <*> (Bytes . asHex <$> get "hex" str)) x
