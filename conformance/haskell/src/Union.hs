{-# LANGUAGE UndecidableSuperClasses #-}
-- | Trees whose layers come from a list of shapes.
--
-- A shape is a functor with one constructor. A 'Union' is one shape of a list,
-- and a 'Tree' is the fixed point of a union. An algebra is a class with one
-- instance for each shape, and 'over' gives the algebra of the whole list. So
-- another list of shapes is another language, and an algebra that has no
-- instance for a shape is not defined on the trees that hold it.
module Union
  ( Shape, Union, Tree (.., Term), type (:<), pattern Is, On
  , over, split, wider
  ) where

import Data.Coerce (coerce)
import Data.Functor.Foldable
import Data.Kind (Constraint, Type)
import Data.SOP hiding (Shape)
import Data.Text (Text)
import qualified Data.Text as T

import Form
import Literal (Literal)

type Shape = Type -> Type

-- | A shape at the type of its children.
newtype At a f = At (f a)
deriving newtype instance Eq (f a) => Eq (At a f)
deriving newtype instance Ord (f a) => Ord (At a f)

-- | One of the shapes @fs@.
newtype Union (fs :: [Shape]) a = Union (NS (At a) fs)
deriving newtype instance All (Compose Eq (At a)) fs => Eq (Union fs a)
deriving newtype instance (All (Compose Eq (At a)) fs, All (Compose Ord (At a)) fs) => Ord (Union fs a)

-- | The algebra of a list of shapes, from the algebra of each.
over :: forall c fs a r. All c fs => (forall f. c f => f a -> r) -> Union fs a -> r
over algebra (Union shape) = hcollapse (hcmap (Proxy @c) (\(At x) -> K (algebra x)) shape)

instance All Functor fs => Functor (Union fs) where
  fmap g (Union shape) = Union (hcmap (Proxy @Functor) (\(At x) -> At (g <$> x)) shape)

instance All Foldable fs => Foldable (Union fs) where
  foldMap g = over @Foldable (foldMap g)

instance (All Functor fs, All Foldable fs, All Traversable fs) => Traversable (Union fs) where
  traverse g (Union shape) = Union <$> hctraverse' (Proxy @Traversable) (\(At x) -> At <$> traverse g x) shape

-- | The constraint @c@ on the shape @f@ at the type @a@ of its children.
class c (f a) => On (c :: Type -> Constraint) a f
instance c (f a) => On c a f

-- | The shape @f@ is in the list @fs@.
class f :< fs where
  inject :: f a -> Union fs a
  match :: Union fs a -> Maybe (f a)

instance {-# OVERLAPPING #-} f :< (f : fs) where
  inject = Union . Z . At
  match = either Just (const Nothing) . split

instance f :< fs => f :< (g : fs) where
  inject = wider . inject
  match = either (const Nothing) match . split

-- | A layer that has the shape @f@.
pattern Is :: f :< fs => f a -> Union fs a
pattern Is shape <- (match -> Just shape)
  where Is shape = inject shape

-- | Take the first shape out of the list.
split :: Union (f : fs) a -> Either (f a) (Union fs a)
split (Union (Z (At x))) = Left x
split (Union (S shape)) = Right (Union shape)

-- | Put one more shape in the list.
wider :: Union fs a -> Union (f : fs) a
wider (Union shape) = Union (S shape)

-- | A union has a constructor for each shape of the list.
instance All (On Variants a) fs => Variants (Union fs a) where
  cases = Fields (over @(On Variants a) out) (concat (hcollapse (hcliftA (Proxy @(On Variants a)) (K . placed) (injections @fs))))
    where
      out :: forall f. Variants (f a) => f a -> (Text, [(Text, Literal)])
      out = let Fields write' _ = cases in write'
      placed (Fn put) = let Fields _ into = cases in [(name, Union . unK . put . At <$> x) | (name, x) <- into]

instance Variants (Union fs a) => Written (Union fs a)
instance Variants (Union fs a) => Show (Union fs a) where show = T.unpack . printed form

-- | A term of the language @fs@.
newtype Tree fs = Tree (Union fs (Tree fs))
deriving newtype instance Eq (Union fs (Tree fs)) => Eq (Tree fs)
deriving newtype instance (Eq (Tree fs), Ord (Union fs (Tree fs))) => Ord (Tree fs)

type instance Base (Tree fs) = Union fs
instance All Functor fs => Recursive (Tree fs) where project (Tree layer) = layer
instance All Functor fs => Corecursive (Tree fs) where embed = Tree

instance Written (Union fs (Tree fs)) => Written (Tree fs) where form = coerce (form @(Union fs (Tree fs)))
instance Written (Tree fs) => Show (Tree fs) where show = T.unpack . printed form

-- | A tree whose outermost layer has the shape @f@.
pattern Term :: f :< fs => f (Tree fs) -> Tree fs
pattern Term shape = Tree (Is shape)
