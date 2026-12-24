-- | The entries of DIFFERENCES.md that a random store can show.
module Known (known, seeds) where

import Data.Text (Text)

import Case

-- | A seed for each entry, at which its case shows.
seeds :: [(Int, Int)]
seeds = []

-- | The entries whose case a store holds, each with the answers that it
-- changes.
known :: Case -> [(Int, [Text])]
known _ = []
