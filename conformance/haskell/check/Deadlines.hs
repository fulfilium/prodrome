-- | The worked examples of a missed deadline (SPEC §7.6): which deadline a todo
-- has after its spec changed, and what a missed todo reads and is worth. No
-- vector file holds a course or a price.
module Deadlines (examples) where

import Control.Category ((>>>))
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Text (Text)
import Text.Printf (printf)

import Body (limitByDefault)
import Book hiding (examples)
import Dag (Dag)
import Event
import Fold (Moment (..))
import Form (OrBlank (..), OrEmpty (..), OrNone (..))
import Goals
import Literal
import Object (nameOf)
import Plan
import Standing (everything)
import Term
import Vector (Check, expect)

examples :: Check
examples = concat
  [ course' "moved once" once (day' 12) (Just (day' 10)) "missed 0.100"
  , prices "moved once, beside a todo with that deadline from the start" (once >>> over (ends 10)) (day' 9) [("a", "0.844"), ("b", "0.844")]
  , prices "moved once, both missed" (once >>> over (ends 10)) (day' 12) [("a", "1.000"), ("b", "1.000")]
  , course' "moved once, before the new end" once (day' 6) (Just (day' 10)) "ongoing 0.980"
  , course' "moved twice, before the last end" twice (day' 12) (Just (day' 15)) "ongoing 0.980"
  , course' "moved twice" twice (day' 16) (Just (day' 15)) "missed 0.100"
  , course' "moved after it had passed" late (day' 8) (Just (day' 10)) "ongoing 0.800"
  , course' "moved after it had passed, and the new end passed" late (day' 11) (Just (day' 10)) "missed 0.100"
  , course' "moved to an end that had passed" (from 1 (flat 0.4) >>> from 12 (ends 10)) (day' 13) (Just (day' 10)) "missed 0.100"
  , course' "taken away" (from 1 (ends 5) >>> from 3 (flat 0.4)) (day' 12) Nothing "ongoing 0.400"
  , course' "revised to a recurring term" (from 1 (ends 5) >>> from 3 recurs) (day' 12) Nothing "ongoing 0.100"
  , course' "a reference to a recurring todo" (from 1 (bare "b") >>> on "b" 1 recurs) (day' 12) Nothing "ongoing 0.100"
  , course' "a reference to a decay that ended" (from 1 (bare "d") >>> on "d" 1 (ends 5)) (day' 12) (Just (day' 5)) "missed 0.100"
  , course' "a reference that was on a loop" (from 1 (bare "d") >>> on "d" 1 (bare "a") >>> on "d" 3 (ends 5)) (day' 12) (Just (day' 5)) "missed 0.100"
  , course' "a reference with a loop after the end" (loopFrom 7) (day' 2) (Just (day' 5)) "ongoing 0.980"
  , course' "a reference with a loop before the end" (loopFrom 4) (day' 2) Nothing "ongoing 0.980"
  , course' "a reference on a loop at the instant of the plan" (loopFrom 7) (day' 8) Nothing "ongoing, no value"
  , course' "a todo with a sub-todo" (from 1 (ends 5) >>> write (about "a" (day' 1) "ada" record)) (day' 12) Nothing "ongoing 0.550"
  , prices "a group before the miss of a todo with no value" silent (day' 4) [("goal", "0.500")]
  , prices "a group after the miss of a todo with no value" silent (day' 6) [("goal", "0.500"), ("a", "1.000")]
  ]
  where
    once = from 1 (ends 5) >>> from 3 (ends 10)
    twice = once >>> from 4 (ends 15)
    late = from 1 (ends 5) >>> from 7 (ends 10)
    -- A plan reads no event after its instant, so the term holds the later loop.
    loopFrom d = from 1 (bare "d") >>> on "d" 1 (Term (Piecewise (ends 5) (Rising [Piece (day' d) (bare "a")])))
    over b = on "goal" 1 (allOf (bare <$> "a" :| ["b"])) . on "b" 1 b
    silent = over (flat 0.5)
      >>> write (about "a" (day' 1) "ada" (Created "a"))
      >>> write (about "a" (day' 1) "ada" (EffectsRevised (Due (day' 5) (M.singleton "c" (Outcome (Move (AtMost 0.5) 1) 0.5)))))
    recurs = Term (Recur "a" (day' 1) (ends 5) (ends 5))
    ends d = decay 0.8 0.1 (day' d) 2
    record = Authored "Note" (day' 1) "text" (OrNone Nothing) mempty (OrBlank Nothing) mempty mempty Nothing (OrEmpty [SubTodo "one" False]) mempty
    on x d = spec x (day' d)
    from d f = on "a" d f

-- | The price of each todo, or its level where it has no price.
prices :: Text -> (Dag -> Dag) -> Time -> [(Text, String)] -> Check
prices what writes = list what (writes genesis)

day' :: Integer -> Time
day' d = clock 1 d 0

-- | The deadline of the todo @a@ at an instant, and what the todo reads there.
course' :: Text -> (Dag -> Dag) -> Time -> Maybe Time -> String -> Check
course' what writes now deadline want = expect what (Just (deadline, want)) (seen . (.course) <$> M.lookup (nameOf root, "a") (facts plan))
  where
    plan = goals limitByDefault M.empty (writes genesis) (Moment now everything)
    seen c = (case c of Lasting _ -> Nothing; Missable _ end' -> Just end', case answer c now of Ongoing x -> "ongoing" ++ value' x; Missed x -> "missed" ++ value' x)
    value' = maybe ", no value" (\x -> printf " %.3f" (fromRational x :: Double))
