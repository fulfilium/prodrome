{-# LANGUAGE NoFieldSelectors #-}
-- | SPEC §3: the objects, their names, and what each one rests on.
--
-- An object is one of the shapes below. A shape is a functor of the names that
-- it rests on, so the edges of the graph are what the functor holds. The
-- declaration of each shape is its literal form, field by field.
--
-- An event is a literal here. A schema reads it (§4, §6); the graph does not.
module Object
  ( Name, Object, Objects, object, admitted, nameOf, eventId, parentsOf, eventOf, signedBytes
  , Genesis (..), Change (..), Snapshot (..), Sealed (..), Woven (..), Signed (..)
  , KeyAdded (..), KeyRevoked (..)
  , Names (..), Previous (..), Key (..), Actor (..), Prodrome (..), prodromeOf, starts, isLegacyRoot
  ) where

import qualified Data.ByteString as B
import Data.Coerce (coerce)
import Data.Proxy (Proxy (..))
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import GHC.Generics (Generic)
import GHC.TypeLits (KnownNat, Nat, natVal)

import Ed25519 (isPoint)
import Flow
import Form
import Hex
import Literal
import Union

-- | The sha256 of a print, in lowercase hex.
type Name = Hex 64

type Objects =
  '[ Genesis, Change, Snapshot, Sealed, Woven, Signed, KeyAdded, KeyRevoked ]

type Object = Union Objects Name

data Genesis name = Genesis { label :: Text, nonce :: Hex 32 }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data Change name = Change { genesis :: name, deps :: Names 0 name, event :: Literal }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data Snapshot name = Snapshot { genesis :: name, tips :: Names 1 name, previous :: Previous name }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data Sealed name = Sealed { prev :: Previous name, event :: Literal }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data Woven name = Woven { parents :: Names 2 name, event :: OrNone Literal }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data Signed name = Signed { object :: name, key :: Key, signature :: Hex 128 }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data KeyAdded name = KeyAdded { genesis :: name, actor :: Actor, key :: Key }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

data KeyRevoked name = KeyRevoked { genesis :: name, deps :: Names 0 name, actor :: Actor, key :: Key }
  deriving (Eq, Generic, Functor, Foldable, Traversable)

object :: Form Object
object = form

-- | An object that a store writes: a reader can parse its print.
admitted :: Object -> Either Why Object
admitted o
  | deep > nesting = Left (T.concat
      [ "the print of the object nests ", T.pack (show deep), " levels deep, and a reader parses "
      , "an object to 128 levels: write a value that nests less deep" ])
  | otherwise = Right o
  where deep = nests (write object o)

nameOf :: Object -> Name
nameOf = printed object &. sha256

eventId :: Literal -> Name
eventId = render &. sha256

-- | The names that an object rests on. This is the causal order: each reading
-- of the graph reads these and nothing else.
parentsOf :: Object -> [Name]
parentsOf = foldMap pure &. distinct

-- * What the graph asks of a shape

-- | The prodrome that an object lies in.
data Prodrome name
  = Itself       -- ^ it starts one
  | Of name      -- ^ the one of this genesis
  | With name    -- ^ the one of this object
  | Legacy       -- ^ the one that holds each legacy object

class Stored shape where
  prodrome :: shape name -> Prodrome name

  -- | The event that the object holds.
  held :: shape name -> Maybe Literal
  held = const Nothing

instance Stored Genesis    where prodrome _ = Itself
instance Stored Change     where { prodrome o = Of o.genesis; held o = Just o.event }
instance Stored Snapshot   where prodrome o = Of o.genesis
instance Stored Sealed     where { prodrome _ = Legacy; held o = Just o.event }
instance Stored Woven      where { prodrome _ = Legacy; held o = coerce o.event }
instance Stored Signed     where prodrome o = With o.object
instance Stored KeyAdded   where prodrome o = Of o.genesis
instance Stored KeyRevoked where prodrome o = Of o.genesis

prodromeOf :: Object -> Prodrome Name
prodromeOf = over @Stored prodrome

eventOf :: Object -> Maybe Literal
eventOf = over @Stored held

-- | Whether an object is one that a prodrome starts at.
starts :: Object -> Bool
starts o = isLegacyRoot o || case prodromeOf o of { Itself -> True; _ -> False }

-- | A legacy chain starts at an object that rests on none.
isLegacyRoot :: Object -> Bool
isLegacyRoot = \case
  Is (Sealed (Previous Nothing) _) -> True
  _ -> False

-- * What a field holds

-- | At least so many names, sorted and distinct.
newtype Names (least :: Nat) name = Names [name]
  deriving stock (Functor, Foldable, Traversable)
  deriving newtype (Eq, Show)
instance (KnownNat least, Ord name, Written name) => Written (Names least name) where
  form = coerce (form @[name] & must rule \names -> names == distinct names && length names >= least)
    where
      rule = T.pack ("be " ++ show least ++ " or more names, sorted and distinct")
      least = fromInteger (natVal (Proxy @least))

-- | A name, or @''@ where there is none. A literal always states it.
newtype Previous name = Previous (Maybe name)
  deriving stock (Functor, Foldable, Traversable)
  deriving newtype (Eq, Show)
instance Written name => Written (Previous name) where form = coerce (form @(OrBlank name))

-- | A public key: the bytes of a point of the curve.
newtype Key = Key (Hex 64) deriving newtype (Eq, Show)
instance Written Key where form = coerce (form @(Hex 64) & must "be a point of the curve" (bytesOf &. isPoint))

newtype Actor = Actor { who :: Text } deriving newtype (Eq, Ord, Show)
instance Written Actor where form = coerce actorName

-- | What a signature of the object @name@ signs.
signedBytes :: Name -> B.ByteString
signedBytes name = encodeUtf8 ("prodrome object " <> digits name)
