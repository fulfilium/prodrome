-- | @hash.py@: the own bytes of each layer of a term and its hash (SPEC §7.4).
module Hashes (hashes, layerRow) where

import Data.Text (Text)

import Chain (normalize)
import Form
import Literal
import Object (hexOf)
import Term
import Vector

hashes :: Literal -> Check
hashes file = check "hash.py" (row "Hashes" (get "cases" (listOf hashCase)) file) concat

hashCase :: Literal -> Either Why Check
hashCase = row "HashCase" $ do
  why <- get "why" str
  source <- get "term" raw
  wanted <- get "layers" (listOf layerRow)
  whole <- get "hash" str
  pure $ check why (termOf source) $ \t ->
    let found = layers (write form t) in
    expect "layers" wanted [(hexOf mine, name) | (mine, name) <- found] ++ expect "hash" whole (snd (last found))

-- | A term of the file: its literal, or the normal form of one.
termOf :: Literal -> Either Why Term
termOf = \case
  Apply "Normal" [(_, Str s)] -> asTerm . normalize <$> parsed term s
  Str s -> parsed form s
  x -> readAt form "" x

layerRow :: Literal -> Either Why (Text, Text)
layerRow = row "Layer" ((,) <$> get "own" str <*> get "hash" str)
