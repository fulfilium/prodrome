-- | SPEC §3: bytes as lowercase hex digits, and the hash that names a text.
module Hex (Hex (..), hexIn, isHex, hexOf, bytesOf, sha256, hashOfBytes) where

import qualified Crypto.Hash.SHA256 as SHA256
import qualified Data.ByteString as B
import Data.Coerce (coerce)
import Data.Proxy (Proxy (..))
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import GHC.TypeLits (KnownNat, Nat, natVal)

import Flow
import Form
import Literal (hex)

-- | So many lowercase hex digits. The type states how many, so a name and a
-- signature do not mix.
newtype Hex (count :: Nat) = Hex { digits :: Text } deriving newtype (Eq, Ord, Show)

instance KnownNat count => Written (Hex count) where
  form = coerce (text & must (T.pack ("be " ++ show count ++ " lowercase hex digits")) (isHex count))
    where count = fromInteger (natVal (Proxy @count))

-- | A text as so many digits, where it is that.
hexIn :: forall count. KnownNat count => Text -> Maybe (Hex count)
hexIn s = if isHex (fromInteger (natVal (Proxy @count))) s then Just (Hex s) else Nothing

isHex :: Int -> Text -> Bool
isHex count s = T.length s == count && T.all (`elem` ("0123456789abcdef" :: String)) s

hexOf :: B.ByteString -> Hex count
hexOf = B.unpack &. concatMap (hex &. pad) &. T.pack &. Hex
  where pad s = if length s < 2 then '0' : s else s

-- | The bytes of an even number of digits.
bytesOf :: Hex count -> B.ByteString
bytesOf = digits &. T.chunksOf 2 &. map byte &. B.pack
  where
    byte = T.foldl' (\n c -> 16 * n + digit c) 0
    digit c = fromIntegral (length (takeWhile (/= c) "0123456789abcdef"))

-- | The name of a text: the SHA-256 of its UTF-8 bytes.
sha256 :: Text -> Hex 64
sha256 = encodeUtf8 &. hashOfBytes

hashOfBytes :: B.ByteString -> Hex 64
hashOfBytes = SHA256.hash &. hexOf
