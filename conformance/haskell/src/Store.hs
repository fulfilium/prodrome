-- | SPEC §3: what a writer adds to a graph. Each write is a function of the
-- history that the writer holds, so two writers that hold the same history
-- write the same bytes.
module Store (Writer, append, snapshot, wrote) where

import Control.Monad.Trans.Class (lift)
import Control.Monad.Trans.State.Strict
import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import qualified Data.Text as T

import Dag
import Flow
import Fold
import Form
import Hex
import Literal
import Object
import Union

-- | A writer holds a graph, and a write adds at most one object to it. The
-- name of an object answers the write: a replay adds nothing, because an object
-- that says the same is there already.
type Writer = StateT Dag (Either Why)

-- | The graph after some writes.
wrote :: Dag -> Writer a -> Either Why Dag
wrote = flip execStateT

-- | Append an event to the prodrome of a genesis. The change rests on the heads
-- of its entity: what the writer saw of it.
append :: Eq r => Schema e r -> Name -> e -> Writer Name
append s g e = do
  held <- gets history
  placed <- lift (linear held)
  let l = sideOf s held
      mine = M.findWithDefault [] (g, s.entity e) l.streams
      twins = [name | (name, twin) <- mine, printed s.events twin == printed s.events e]
      heads = mine &> fst & frontier l.ancestry & distinct
      astray (_, constructor, name) = M.lookup name held
        & maybe False (eventOf &. fmap constructorOf &. (/= Just constructor))
  case filter (`elem` twins) placed of
    first : _ -> pure first
    [] | r : _ <- below s e (map snd mine) ->
           refuse ["the write is below what the register ", s.called r, " reads"]
       | (at, _, name) : _ <- filter astray (s.cites e) ->
           refuse [at, " names ", digits name, ", an object of another kind"]
       | otherwise -> add (Is (Change g (Names heads) (write s.events e)))
  where refuse = lift . Left . T.concat

-- | Attest the tips of a prodrome. The last snapshot among them is the
-- previous one, and not a tip of the new one. The last snapshot answers where
-- nothing is written since.
snapshot :: Name -> Writer Name
snapshot g = do
  held <- gets history
  placed <- lift (linear held)
  let ends = filter (rootOf held &. (== Just g)) (tipsOf held)
      isSnapshot name = or [True | Just (Is Snapshot {}) <- [M.lookup name held]]
      previous = listToMaybe (filter isSnapshot (reverse (filter (`elem` ends) placed)))
  case (previous, filter ((/= previous) . Just) ends) of
    (Just name, []) -> pure name
    (_, rest) -> add (Is (Snapshot g (Names rest) (Previous previous)))

add :: Object -> Writer Name
add o = do
  _ <- lift (admitted o)
  nameOf o <$ modify (M.insert (nameOf o) o)
