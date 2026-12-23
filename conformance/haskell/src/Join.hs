-- | SPEC §6, item 8: the list of several stores.
--
-- A join is the union of the histories of some addresses, so nothing of it
-- depends on their order. An address and a store differ: two addresses that
-- hold one prodrome in common are copies of one store.
module Join (Address (..), sharing, shownOf, Joined (..), Wait (..), joinedRows) where

import Data.List (partition)
import Data.Map (Map)
import qualified Data.Map as M
import qualified Data.Set as S
import Data.Text (Text)

import Dag
import Fold (Moment (..), sideOf)
import Link
import Object (Name, Object (Genesis))
import Todo (todos)
import View

-- | A place that serves objects, and the genesis that the host expects there.
data Address = Address { pin :: Maybe Name, objects :: Dag }

-- | The histories of the stores. An address without the genesis of its pin is
-- in no store.
sharing :: [Address] -> [Dag]
sharing addresses = foldr merge [] [h | Address p objects' <- addresses, let h = history objects', maybe True (`M.member` h) p]
  where merge h stores = let (same, others) = partition (not . S.disjoint (rootsIn h) . rootsIn) stores in M.unions (h : same) : others

-- | The prodromes that a history holds. A legacy chain is known by its root.
rootsIn :: Dag -> S.Set Name
rootsIn h = S.fromList [g | Just g <- map (rootOf h) (M.keys h)]

-- | The history that the list shows: every part, but no legacy chain where two
-- stores or more hold one.
shownOf :: [Dag] -> Dag
shownOf stores = if length (filter (not . M.null . legacy) stores) > 1 then M.unions [M.difference h (legacy h) | h <- stores] else M.unions stores
  where legacy h = M.filterWithKey (\name _ -> maybe True (not . isGenesis h) (rootOf h name)) h
        isGenesis h g = case M.lookup g h of Just Genesis {} -> True; _ -> False

-- | What a reference in force waits for: a row, a key that a shown prodrome
-- does not hold, or a store that the list does not show.
data Wait = Loaded Node | Unheld Node | Elsewhere Text Text deriving (Eq, Ord, Show)

data Joined = Joined { entry :: Entry, waits :: [Wait], waitedBy :: [Node] } deriving (Eq, Show)

-- | The rows of the list, in its order.
joinedRows :: Integer -> Map Text Name -> [Address] -> Moment -> [Joined]
joinedRows limit named addresses m = [Joined e (waitsOf e) [node e' | e' <- rows, Loaded (node e) `elem` waitsOf e'] | e <- rows]
  where
    shown = shownOf (sharing addresses)
    rows = inListOrder (filter (exists (time m)) (entries limit named shown m))
    stores = storesOf limit named shown (sideOf todos shown) m
    waitsOf e = map wait (inForceOf stores (node e) (time m))
    wait = \case
      Right n | n `elem` map node rows -> Loaded n
              | otherwise -> Unheld n
      Left (LacksEntity g x) -> Unheld (g, x)
      Left (LacksStore s x) -> Elsewhere s x
