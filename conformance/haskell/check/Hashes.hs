-- | @hash.py@: the own bytes of each layer of a term and its hash (SPEC §7.4).
module Hashes (hashes, layerRow) where

import Data.Text (Text)
import qualified Data.Text as T
import qualified Data.ByteString as B

import Form
import Literal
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
    let found = layers (write termAsStored t) in
    expect "layers" wanted [(hexOf mine, name) | (mine, name) <- found] ++ expect "hash" whole (snd (last found))

-- | A term of the file: its literal, or the normal form of one.
termOf :: Literal -> Either Why Term
termOf = \case
  Apply "Normal" [(_, Str s)] -> normalize <$> parsed term s
  Str s -> parsed termAsStored s
  x -> readAt termAsStored "" x

layerRow :: Literal -> Either Why (Text, Text)
layerRow = row "Layer" ((,) <$> get "own" str <*> get "hash" str)

hexOf :: B.ByteString -> Text
hexOf = T.pack . concatMap (pad . hex) . B.unpack where pad s = if length s < 2 then '0' : s else s
