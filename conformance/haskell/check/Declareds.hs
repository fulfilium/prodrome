{-# LANGUAGE NoFieldSelectors #-}
-- | @declared_term.py@: events of a declared schema that hold terms.
module Declareds (declaredTerms) where

import Data.Text (Text)
import GHC.Generics (Generic)

import Declared
import Flow
import Fold
import Form
import Hex
import Literal
import Object
import Union
import Vector

data DeclaredTerms = DeclaredTerms { schema :: Text, genesis :: Text, cases :: [DeclaredCase] }
  deriving (Generic, Written)

data DeclaredCase = DeclaredCase
  { why :: Text, event :: Text, canonical, object :: Maybe Text, name :: Maybe Name, says :: Maybe Text }
  deriving (Generic, Written)

declaredTerms :: Literal -> Check
declaredTerms = rows @DeclaredTerms "declared_term.py" \file -> check "schema" (admit file.schema) \schema ->
  let s = declared schema
      placed e = admitted (Is (Change (sha256 file.genesis) (Names []) e))
  in file.cases & concatMap \c ->
    let got = write s.events <$> parsed s.events c.event >>= \e -> (,) e <$> placed e
    in case (c.canonical, got) of
      (Nothing, Left refusal) -> maybe (holds c.why True) (\says -> expect c.why says refusal) c.says
      (Nothing, Right _) -> holds (c.why <> ": is refused") False
      (Just _, _) -> check c.why got \(e, o) ->
        expect "canonical, object, name" (c.canonical, c.object, c.name)
          (Just (render e), Just (printed form o), Just (nameOf o))
