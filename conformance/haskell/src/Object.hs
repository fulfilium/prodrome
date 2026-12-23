-- | SPEC §3: the objects, their names, and what each one rests on.
--
-- An event is a literal here. A schema reads it (§4, §6); the graph does not.
module Object
  ( Name, Object (..), object, admitted, nameOf, eventId, parentsOf, eventOf, signedBytes
  , nameForm, namesForm, hexOf, isHex, asHex
  ) where

import qualified Data.ByteString as B
import Data.List (nub, sort)
import Data.Maybe (maybeToList)
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)

import Ed25519 (isPoint)
import Form
import Literal

-- | The sha256 of a print, in lowercase hex.
type Name = Text

data Object
  = Genesis { label, nonce :: Text }
  | Change { genesis :: Name, deps :: [Name], event :: Literal }
  | Snapshot { genesis :: Name, tips :: [Name], previous :: Maybe Name }
  | Sealed { prev :: Maybe Name, event :: Literal }
  | Woven { parents :: [Name], merged :: Maybe Literal }
  | Signed { object_, key, signature :: Text }
  | KeyAdded { genesis :: Name, actor, key :: Text }
  | KeyRevoked { genesis :: Name, deps :: [Name], actor, key :: Text }
  deriving (Eq, Show)

object :: Form Object
object = variants
  [ ("Genesis", Genesis <$> field "label" text label <*> field "nonce" (hexadecimal 32) nonce)
  , ("Change", Change <$> field "genesis" nameForm genesis <*> field "deps" (namesForm 0) deps <*> field "event" free event)
  , ("Snapshot", Snapshot <$> field "genesis" nameForm genesis <*> field "tips" (namesForm 1) tips <*> field "previous" orEmpty previous)
  , ("Sealed", Sealed <$> field "prev" orEmpty prev <*> field "event" free event)
  , ("Woven", Woven <$> field "parents" (namesForm 2) parents <*> field "event" (orNone free) merged)
  , ("Signed", Signed <$> field "object" nameForm object_ <*> field "key" keyForm key <*> field "signature" (hexadecimal 128) signature)
  , ("KeyAdded", KeyAdded <$> field "genesis" nameForm genesis <*> field "actor" text actor <*> field "key" keyForm key)
  , ("KeyRevoked", KeyRevoked <$> field "genesis" nameForm genesis <*> field "deps" (namesForm 0) deps <*> field "actor" text actor <*> field "key" keyForm key)
  ]
  where free = Form id (const Right)

-- | An object that a store writes: a reader can parse its print.
admitted :: Object -> Either Why Object
admitted o
  | deep > nesting = Left (T.concat ["the print of the object nests ", T.pack (show deep), " levels deep, and a reader parses an object to 128 levels: write a value that nests less deep"])
  | otherwise = Right o
  where
    deep = levels (write object o)
    levels = \case
      Tuple xs -> under xs
      Apply _ args -> under (map snd args)
      _ -> 0
    under xs = maximum (0 : map ((+ 1) . levels) xs)

nameForm :: Form Name
nameForm = hexadecimal 64

-- | A public key: the bytes of a point of the curve.
keyForm :: Form Text
keyForm = refine nameForm (\k -> if isPoint (asHex k) then Nothing else Just "must be a point of the curve")

hexadecimal :: Int -> Form Text
hexadecimal n = refine text $ \s ->
  if isHex n s then Nothing else Just (T.pack ("must be " ++ show n ++ " lowercase hex digits"))

isHex :: Int -> Text -> Bool
isHex n s = T.length s == n && T.all (`elem` ("0123456789abcdef" :: String)) s

-- | A name, or @''@ where there is none.
orEmpty :: Form (Maybe Name)
orEmpty = Form (Str . maybe "" id) $ \place -> \case
  Str "" -> Right Nothing
  x -> Just <$> readAt nameForm place x

-- | At least @least@ names, sorted and distinct.
namesForm :: Int -> Form [Name]
namesForm least = refine (tupleOf nameForm) $ \names ->
  if names == sort (nub names) && length names >= least then Nothing
  else Just (T.pack ("must be " ++ show least ++ " or more names, sorted and distinct"))

nameOf :: Object -> Name
nameOf = sha256 . printed object

eventId :: Literal -> Name
eventId = sha256 . render

-- | The edges an object names and the genesis it names. This is the causal
-- order: each reading of the graph reads these and nothing else.
parentsOf :: Object -> [Name]
parentsOf = sort . nub . \case
  Genesis {} -> []
  Change g ds _ -> g : ds
  Snapshot g ts p -> g : maybeToList p ++ ts
  Sealed p _ -> maybeToList p
  Woven ps _ -> ps
  Signed o _ _ -> [o]
  KeyAdded g _ _ -> [g]
  KeyRevoked g ds _ _ -> g : ds

eventOf :: Object -> Maybe Literal
eventOf = \case
  Change _ _ e -> Just e
  Sealed _ e -> Just e
  Woven _ e -> e
  _ -> Nothing

-- | What a signature of the object @name@ signs.
signedBytes :: Name -> B.ByteString
signedBytes name = encodeUtf8 ("prodrome object " <> name)

hexOf :: B.ByteString -> Text
hexOf = T.pack . concatMap (pad . hex) . B.unpack where pad s = if length s < 2 then '0' : s else s

-- | The bytes of an even number of hex digits.
asHex :: Text -> B.ByteString
asHex = B.pack . map byte . T.chunksOf 2
  where byte = T.foldl' (\n c -> 16 * n + digit c) 0
        digit c = fromIntegral (length (takeWhile (/= c) "0123456789abcdef"))
