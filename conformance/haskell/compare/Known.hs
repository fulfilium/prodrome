-- | The entries of DIFFERENCES.md that a random store can show.
module Known (known, seeds) where

import Data.Maybe (isNothing)
import Data.Text (Text)

import Case
import Flow
import Fold (Moment (time))
import Link (Node, Standing (Closed), functionOf, link)
import Literal (Time)
import Term (Decay (..))
import Union
import Verify (Finding (kind))
import View

-- | A seed for each entry, at which its case shows.
seeds :: [(Int, Int)]
seeds = [(6, 5093), (9, 139194)]

-- | The entries whose case a store holds, each with the answers that it
-- changes.
known :: Case -> [(Int, [Text])]
known c = [(n, answers) | (n, answers, True) <- entriesOf]
  where
    entriesOf =
      [ (6, ["number", "a sentence"], all (`elem` map kind c.found) ["broken", "dated"])
      , (9, ["price", "level"], any (node &. hidesItsEnd c) c.rows)
      ]

-- | Whether the link of a todo is a decay that ended, over the whole of time,
-- where the function of the todo is no decay as it is stored.
hidesItsEnd :: Case -> Node -> Bool
hidesItsEnd c n = isNothing (endOf (functionOf c.stores n)) && case link c.stores n of
  [(_, Closed t)] -> any (<= c.moment.time) (endOf t)
  _ -> False

-- | The end of a decay.
endOf :: Decay :< fs => Tree fs -> Maybe Time
endOf = \case
  Term Decay { endDate = ends } -> Just ends
  _ -> Nothing
