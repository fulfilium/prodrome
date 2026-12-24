-- | SPEC §3: what a writer adds to a graph. Each write is a function of the
-- history that the writer holds, so two writers that hold the same history
-- write the same bytes.
module Store (Written, append, snapshot) where

import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import qualified Data.Set as S
import qualified Data.Text as T

import Dag
import Fold
import Form hiding (Written)
import Literal
import Object

-- | The name that answers a write, and the object that the write adds. A
-- replay adds nothing: an object that says the same is there already.
type Written = Either Why (Name, Maybe Object)

-- | Append an event to the prodrome of a genesis. The change rests on the heads
-- of its entity: what the writer saw of it.
append :: Eq r => Schema e r -> Name -> e -> Dag -> Written
append s g e dag = do
  order' <- linear held
  let l = sideOf s held
      mine = M.findWithDefault [] (g, entity s e) (streams l)
      twins = [name | (name, e') <- mine, printed (events s) e' == printed (events s) e]
      heads = S.toAscList (S.fromList (frontier (ancestry l) (map fst mine)))
  case filter (`elem` twins) order' of
    first : _ -> Right (first, Nothing)
    [] | r : _ <- below s e (map snd mine) -> Left ("the write is below what the register " <> called s r <> " reads")
       | (at, _, name) : _ <- filter astray (cites s e) -> Left (T.concat [at, " names ", name, ", an object of another kind"])
       | otherwise -> added <$> admitted (Change g heads (write (events s) e))
  where
    held = history dag
    astray (_, constructor, name) = maybe False ((/= Just constructor) . fmap constructorOf . eventOf) (M.lookup name held)

-- | Attest the tips of a prodrome. The last snapshot among them is the
-- previous one, and not a tip of the new one. The last snapshot answers where nothing is
-- written since.
snapshot :: Name -> Dag -> Written
snapshot g dag = do
  latest <- filter (`elem` ends) . reverse <$> linear held
  let previous = listToMaybe [name | name <- latest, Just Snapshot {} <- [M.lookup name held]]
  pure $ case (previous, [name | name <- ends, Just name /= previous]) of
    (Just name, []) -> (name, Nothing)
    (_, rest) -> added (Snapshot g rest previous)
  where
    held = history dag
    ends = [name | name <- tipsOf held, rootOf held name == Just g]

added :: Object -> (Name, Maybe Object)
added o = (nameOf o, Just o)
