-- | The worked examples of the repository's @README.md@: the prices of a plan
-- with groups, and of a plan with links (SPEC §7.6). No vector file holds a
-- price, so these are the only prices that a text of the repository states.
module Readme (examples) where

import Data.Function ((&))
import qualified Data.Map as M
import Data.Text (Text)
import Text.Printf (printf)

import Body (limitByDefault)
import Dag
import Event
import Fold (Moment (..))
import Goals
import Literal
import Object
import Standing (everything)
import Store
import Term hiding (value)
import Todo (todos)
import Vector (Check, expect)

examples :: Check
examples = concat
  [ prices "groups, 14 September" week (day' 14 0)
      [("write-the-report", "0.212"), ("book-the-hotel", "0.992"), ("water-the-plants", "0.999")]
  , prices "groups, the report is done" weekLater (day' 14 12) [("water-the-plants", "0.977"), ("book-the-hotel", "0.809")]
  , prices "groups, most of" weekLast (day' 14 12) [("water-the-plants", "0.986"), ("book-the-hotel", "0.723")]
  , prices "links, 14 September" release (day' 14 0) [("tests", "0.390"), ("docs", "0.708")]
  , prices "links, the tests are done" (release & write (Completed "tests" (day' 14 10) "ada" "")) (day' 14 12) [("docs", "0.964")]
  ]
  where
    start = day' 8 9
    week = genesis
      & spec "write-the-report" (deadline 15) & spec "book-the-hotel" (term' (Flat 0.6)) & spec "water-the-plants" (term' (Flat 0.8))
      & spec "work" (allOf (-4) [bare "write-the-report", bare "book-the-hotel"])
      & spec "week" (allOf (-4) [bare "work", term' (Offset 0.5 (bare "water-the-plants"))])
    weekLater = week & write (Completed "write-the-report" (day' 14 10) "ada" "")
    weekLast = weekLater & revise 14 11 "work" (allOf 0 [bare "book-the-hotel"])
    release = genesis
      & spec "release" (term' (Flat 0.4)) & write (Created "docs" start "ada" "docs" "") & spec "tests" (deadline 20)
      & spec "app" (allOf (-4) [bare "release"])
      & write (EffectsRevised "docs" start "ada" (Open [("release", Move (Closes (0.2 / 0.6)) 1)]) "")
      & write (EffectsRevised "tests" start "ada" (Due (day' 20 17) [("release", Outcome (Move (Closes (0.5 / 0.6)) 1) 0.2)]) "")
    genesis = let g = Genesis "work" "" in M.singleton (nameOf g) g
    spec x f = write (Created x start "ada" x "") . revise 8 9 x f
    revise d h x f = write (SpecRevised x (day' d h) "ada" f "")
    write e dag = case append todos (head (M.keys (M.filter (== Genesis "work" "") dag))) e dag of
      Right (name, Just o) -> M.insert name o dag
      _ -> dag
    deadline d = term' (Decay 0.55 0.05 (day' d 17) (3 * day) Nothing)
    allOf p ms = term' (Mean [Member 1 m | m <- ms] p)
    bare = term' . Ref
    term' = Term
    day' d h = fromCivil (2026, 9, d) + h * hour

prices :: Text -> Dag -> Time -> [(Text, String)] -> Check
prices what dag now want = expect what (M.fromList want) (M.mapKeys snd (M.map shown (pricesByRoot 0.5 (goals limitByDefault M.empty dag (Moment now everything)) now)))
  where shown r = printf "%.3f" (fromRational r :: Double)
