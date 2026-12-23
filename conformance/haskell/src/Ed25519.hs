-- | SPEC §3: when a signature verifies. This is Ed25519 as RFC 8032 defines
-- it, over integers. It accepts no point of a small order, and no scalar that is
-- not reduced.
module Ed25519 (isPoint, verifies) where

import Crypto.Hash.SHA512 (hash)
import Data.Bits (shiftR, testBit)
import qualified Data.ByteString as B
import Data.Maybe (isJust)

-- | A point of the curve @-x² + y² = 1 + d x² y²@, as @(x : y : z)@.
data Point = Point Integer Integer Integer

p, q, d, i :: Integer
p = 2 ^ (255 :: Int) - 19
q = 2 ^ (252 :: Int) + 27742317777372353535851937790883648493
d = (-121665) * inverse 121666 `mod` p
i = power 2 ((p - 1) `div` 4)

power :: Integer -> Integer -> Integer
power b n
  | n == 0 = 1
  | even n = power (b * b `mod` p) (n `div` 2)
  | otherwise = b * power b (n - 1) `mod` p

inverse :: Integer -> Integer
inverse x = power (x `mod` p) (p - 2)

instance Eq Point where
  Point x y z == Point x' y' z' = (x * z' - x' * z) `mod` p == 0 && (y * z' - y' * z) `mod` p == 0

instance Semigroup Point where
  Point x y z <> Point x' y' z' = Point (a * f * (x * y' + x' * y) `mod` p) (a * g * (y * y' + x * x') `mod` p) (f * g `mod` p)
    where a = z * z' `mod` p
          e = d * (x * x' `mod` p) * (y * y' `mod` p) `mod` p
          f = (a * a - e) `mod` p
          g = (a * a + e) `mod` p

instance Monoid Point where mempty = Point 0 1 1

times :: Integer -> Point -> Point
times n a
  | n == 0 = mempty
  | even n = times (n `div` 2) (a <> a)
  | otherwise = a <> times (n - 1) a

little :: B.ByteString -> Integer
little = B.foldr (\byte n -> 256 * n + toInteger byte) 0

-- | A point is written as its @y@, with the lowest bit of its @x@ on top.
decode :: B.ByteString -> Maybe Point
decode bytes
  | (x * x - x2) `mod` p /= 0 = Nothing
  | otherwise = Just (Point (if odd x == sign then x else p - x) y 1)
  where
    n = little bytes
    sign = testBit n 255
    y = (if sign then n - 2 ^ (255 :: Int) else n) `mod` p
    x2 = (y * y - 1) * inverse (d * y * y + 1) `mod` p
    root = power x2 ((p + 3) `shiftR` 3)
    x = if (root * root - x2) `mod` p == 0 then root else root * i `mod` p

isPoint :: B.ByteString -> Bool
isPoint = isJust . decode

base :: Point
base = maybe mempty id (decode (B.pack (0x58 : replicate 31 0x66)))

-- | Whether a signature of 64 bytes signs a message under a key. The point @R@
-- must have its one canonical encoding, whose @y@ is below @p@ (SPEC §3).
verifies :: B.ByteString -> B.ByteString -> B.ByteString -> Bool
verifies key message signature = case (decode key, decode r) of
  (Just a, Just r') -> s < q && little r `mod` 2 ^ (255 :: Int) < p && times 8 a /= mempty && times 8 r' /= mempty && times s base == r' <> times k a
  _ -> False
  where
    (r, rest) = B.splitAt 32 signature
    s = little rest
    k = little (hash (B.concat [r, key, message])) `mod` q
