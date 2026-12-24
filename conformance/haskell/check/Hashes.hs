{-# LANGUAGE NoFieldSelectors #-}
-- | @hash.py@: the own bytes of each layer of a term and its hash (SPEC §7.4).
module Hashes (hashes, Layer (..), layersOf) where

import Data.Text (Text)
import GHC.Generics (Generic)

import Chain (normalize)
import Flow
import Form
import Hex
import Literal
import Object (Name)
import Term
import Vector

newtype Hashes = Hashes { cases :: [HashCase] } deriving (Generic) deriving anyclass (Written)

data HashCase = HashCase { why :: Text, term :: Literal, layers :: [Layer], hash :: Name }
  deriving (Generic, Written)

-- | A layer: its own bytes, as hex digits, and its hash.
data Layer = Layer { own :: Text, hash :: Name } deriving (Eq, Show, Generic, Written)

hashes :: Literal -> Check
hashes = rows @Hashes "hash.py" \file -> file.cases & concatMap \c ->
  check c.why (termOf c.term) \t ->
    let found = layersOf (write form t) in
    expect "layers" c.layers found ++ expect "hash" [c.hash] (map (.hash) (take 1 (reverse found)))

layersOf :: Literal -> [Layer]
layersOf x = [Layer (digits (hexOf bytes)) name | (bytes, name) <- layers x]

-- | A term of the file: its literal, or the normal form of one.
termOf :: Literal -> Either Why Term
termOf = \case
  Apply "Normal" [(_, Str s)] -> asTerm . normalize <$> parsed term s
  Str s -> parsed form s
  x -> readAt form "" x
