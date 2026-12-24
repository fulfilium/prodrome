-- | The entries of DIFFERENCES.md that a random store can show.
module Known (known, seeds) where

import qualified Data.Map as M
import Data.Maybe (isNothing)
import Data.Text (Text)

import Case
import Event (Effects (..))
import Flow
import Fold (Moment (time))
import Goals (Goals (..), deadlineAt)
import Link (Node, Standing (Closed), link)
import Literal (day)
import Plan (Action (..), Situation (..), days, reads_)
import Term (Decay (..))
import Union
import View
import Words (callsOf)

-- | A seed for each entry, at which its case shows.
seeds :: [(Int, Int)]
seeds = [(9, 3756), (10, 1), (12, 132526)]

-- | The entries whose case a store holds, each with the answers that it
-- changes.
known :: Case -> [(Int, [Text])]
known c = [(n, ["price", "level"]) | (n, True) <- entriesOf]
  where
    entriesOf =
      [ (9, any (node &. missesRevised c) c.rows)
      , (10, missesNothing c)
      , (12, any (groupsACall c) c.rows) ]

-- | Whether a todo missed the deadline of its spec in force, where its link is
-- no decay over the whole of time.
missesRevised :: Case -> Node -> Bool
missesRevised c n = any (fst &. (<= now)) (deadlineAt now linked) && not (alwaysDecays linked)
  where
    now = c.moment.time
    linked = link c.stores n
    alwaysDecays = \case
      [(_, Closed (Term Decay {}))] -> True
      _ -> False

-- | Whether a deadline passes, on a day that a price reads, over a situation
-- that reads no value on that day.
missesNothing :: Case -> Bool
missesNothing c = or
  [ isNothing (reads_ fact.course t)
  | ((g, _), candidates) <- M.toList (works c.plan)
  , Due ends moves <- effects <$> candidates
  , Just fact <- [M.lookup (g, x) (facts c.plan) | x <- M.keys moves]
  , t <- [c.moment.time + d * day | d <- days]
  , ends < t ]

-- | Whether a group is written with a call.
groupsACall :: Case -> Entry -> Bool
groupsACall c e = M.member (node e) (groups c.plan) && not (null (callsOf (function e)))
