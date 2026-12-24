-- | The entries of DIFFERENCES.md that a random store can show.
module Known (known, seeds) where

import Data.Either (isRight, rights)
import Data.Foldable (toList)
import Data.List (nub)
import qualified Data.Map as M
import Data.Maybe (isJust)
import Data.Text (Text)

import Case
import Event (About (..), Authored (..))
import Flow
import qualified Form
import Fold (Moment (time))
import Link (Node, Prodrome (functions), Stores (prodromes), functionOf, inForce, loopPath)
import Literal
import Object (object)
import Script
import Term
import Verify (Finding (kind))
import View

-- | A seed for each entry, at which its case shows.
seeds :: [(Int, Int)]
seeds = [(1, 4674), (3, 50), (6, 5093), (7, 2065), (9, 7179)]

-- | The entries whose case a store holds, each with the answers that it
-- changes.
known :: Case -> [(Int, [Text])]
known c = [(n, answers) | (n, answers, True) <- entriesOf]
  where
    entriesOf =
      [ (1, ["spec", "shown", "value", "waits", "price", "level", "rows"], any (emptied c.script) c.rows)
      , (3, ["price", "level"], loops now)
      , (6, ["number", "a sentence"], all (`elem` map kind c.found) ["broken", "dated"])
      , (7, ["price", "level"], any loops (0 : instants))
      , (9, ["price", "level"], any (node &. ends) c.rows)
      ]
    now = c.moment.time
    loops t = or [isJust (loopPath c.stores (node e) t) | e <- c.rows]
    instants = concatMap (timesIn . Form.write object) (M.elems c.dag)
    ends n = not (isDecay (functionOf c.stores n)) && decays c.stores instants now [] n
    isDecay = \case
      Term Decay {} -> True
      _ -> False

timesIn :: Literal -> [Time]
timesIn = \case
  DateTime t -> [t]
  Tuple xs -> concatMap timesIn xs
  Apply _ xs -> concatMap (snd &. timesIn) xs
  _ -> []

-- | Whether a note left a todo without its function: the note has a checklist,
-- and the function of the todo has an 'Absent' as a part.
emptied :: Script -> Entry -> Bool
emptied s e = or checklists && absent `elem` parts (function e)
  where
    checklists = [ note.todo == snd (node e) | Say _ (Writes _ note) <- s.acts
                 , Is Authored { subtodos = Form.OrEmpty (_ : _) } <- [note.payload] ]
    parts t = t : case t of
      Term (Piecewise h ps) -> concatMap parts (h : map (.term) (toList ps))
      Term (Least ts) -> concatMap parts ts
      _ -> []

-- | Whether the function of a todo reads as a decay that ended: a reference
-- stands for the function of its todo, and a function that changed stands for
-- its piece in force where it is not clean.
decays :: Stores -> [Time] -> Time -> [Node] -> Node -> Bool
decays stores instants now = go
  where
    go seen n = n `notElem` seen && case current n of
      Term Decay { endDate = ends } -> ends <= now
      Term (Ref _) -> next seen n
      Term (RefIn _ _) -> next seen n
      _ -> False
    next seen n = or [go (n : seen) n' | Right n' <- inForceOf stores n now]
    current n = case functionOf stores n of
      Term (Piecewise h (Rising ps)) | not (clean n) -> inForce now h ps
      f -> f

    -- Whether every todo that a function reaches, at any instant, is there and
    -- on no loop.
    clean n = all sound (closure [n])
    sound n = all isRight (readsOf n) && stands n && n `notElem` closure (rights (readsOf n))
    stands (g, x) = maybe False (functions &. M.member x) (M.lookup g (prodromes stores))
    readsOf n = nub (concatMap (inForceOf stores n) (0 : instants))
    closure ns
      | length more == length ns = ns
      | otherwise = closure more
      where more = nub (ns ++ concatMap (readsOf &. rights) ns)
