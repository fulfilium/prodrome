-- | What this program reads in the store of a script.
module Case (Case (..), caseOf, rowsOf, levelOf, priceIn, column) where

import Data.ByteString (ByteString)
import qualified Data.Map as M
import Data.Text (Text)

import Body (limitByDefault)
import Dag
import Definition (Defined, definitions)
import Fold
import Goals
import Link (Node, Stores)
import Meaning (Value)
import Plan (Objective (tree), level)
import Script
import Standing
import Todo (Todos, todos)
import Verify (Entry (Bytes), Finding, verify)
import View hiding (Entry)
import qualified View

data Case = Case
  { script :: Script
  , held :: [(Text, ByteString)]     -- ^ the files, after the damage
  , found :: [Finding]
  , dag :: Dag
  , moment :: Moment
  , writes :: Todos
  , words' :: Log Defined ()
  , rows :: [View.Entry]
  , stores :: Stores
  , plan :: Goals
  , top :: Maybe Node                -- ^ the root of the prices
  }

caseOf :: Script -> Case
caseOf s = Case
  { script = s
  , held
  , found = verify (beside todos definitions) moment.policy (M.fromList [(path, Bytes bytes) | (path, bytes) <- held])
  , dag
  , moment
  , writes
  , words' = sideOf definitions dag
  , rows = entries limitByDefault M.empty dag moment
  , stores = storesOf limitByDefault M.empty dag writes moment
  , plan
  , top
  }
  where
    held = files s
    whole = graph s
    -- A store that verifies has lost whole objects, and nothing that rests on
    -- one.
    dag = M.filterWithKey (\name _ -> pathOf name `elem` map fst held) whole
    moment = Moment s.asked (if s.doubted then reference ["bob"] else everything)
    writes = sideOf todos dag
    plan = goals limitByDefault M.empty dag moment
    -- The command line prices each todo against the root of the prodrome whose
    -- genesis has the least name (SPEC §7.6).
    top = case roots plan (Just (minimum (geneses whole))) of
      [root] -> Just root
      _ -> Nothing

-- | The rows of the todos of a name: one for each prodrome that has one.
rowsOf :: Case -> Text -> [View.Entry]
rowsOf c x = [e | e <- c.rows, snd (node e) == x]

levelOf :: Case -> View.Entry -> Value
levelOf c e = tree o (level o now M.empty (\_ _ -> 1)) now
  where
    o = objective c.plan (node e)
    now = c.moment.time

priceIn :: Case -> View.Entry -> Value
priceIn c e = c.top >>= \root -> priceOf 0.5 c.plan c.moment.time root (node e)

-- | The number of a row in a list: its price, or its level where it has none.
column :: Case -> View.Entry -> Value
column c e = maybe (levelOf c e) Just (priceIn c e)
