-- | The worked examples of a deadline (SPEC §7.6): which deadline a todo has
-- after its spec changed, and what the todo and a goal that it holds down read
-- before and after it. No vector file holds a course or a price.
module Deadlines (examples) where

import Data.List (sort)
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Text (Text)
import Text.Printf (printf)

import Body (limitByDefault)
import Book hiding (examples)
import Dag (Dag)
import Event
import Flow
import Fold (Moment (..))
import Form (OrBlank (..), OrEmpty (..), OrNone (..))
import Goals
import Literal
import Meaning (Value)
import Object (nameOf)
import Plan
import Standing (everything)
import Term
import Vector (Check, expect)

examples :: Check
examples = concat
  [ reads' "moved once"                           once      12 [10] "0.100"
  , reads' "moved once, before the new end"       once      6  [10] "0.980"
  , reads' "moved twice, before the last end"     twice     12 [15] "0.980"
  , reads' "moved twice"                          twice     16 [15] "0.100"
  , reads' "moved after it had passed"            late      8  [10] "0.800"
  , reads' "moved late, and the new end passed"   late      11 [10] "0.100"
  , reads' "moved to an end that had passed"      tooLate   13 [10] "0.100"
  , reads' "taken away"                           takenAway 12 []   "0.400"
  , reads' "revised to a recurring term"          recurring 12 []   "0.100"
  , reads' "a sub-todo beside the decay"          divided   12 [5]  "0.550"
  , reads' "a number beside the decay"            softened  3  [5]  "0.300"
  , reads' "two specs at once"                    atOnce    6  [5, 10] "0.100"

  , reads' "a reference to a recurring todo"      (naming recurs)   12 [] "0.100"
  , reads' "a reference to a decay that ended"    (naming (ends 5)) 12 [] "0.100"
  , reads' "a reference that was on a loop"       (loopUntil 3)     12 [] "0.100"
  , reads' "a reference, a loop after the end"    (loopFrom 7)      2  [] "0.980"
  , reads' "a reference, on a loop now"           (loopFrom 7)      8  [] "no value"

  , worth "moved once, beside a todo with that end" besides 9  [("a", "0.844"), ("b", "0.844")]
  , worth "moved once, beside it, both passed"      besides 12 [("a", "0.841"), ("b", "0.841")]
  , worth "a goal before the deadline"              holding 6  [("b", "0.792")]
  , worth "a goal after the deadline"               holding 12 [("b", "0.440")]
  ]
  where
    once = from 1 (ends 5) &. from 3 (ends 10)
    twice = once &. from 4 (ends 15)
    late = from 1 (ends 5) &. from 7 (ends 10)
    tooLate = from 1 (flat 0.4) &. from 12 (ends 10)
    takenAway = from 1 (ends 5) &. from 3 (flat 0.4)
    recurring = from 1 (ends 5) &. from 3 recurs
    divided = from 1 (ends 5) &. write (about "a" (january 1) "ada" record)
    softened = from 1 (leastOf [flat 0.3, ends 5])
    -- Two writers who did not see each other.
    atOnce dag = from 1 (ends 5) dag <> from 1 (ends 10) dag
    naming f = from 1 (bare "d") &. on "d" 1 f
    loopUntil d = naming (bare "a") &. on "d" d (ends 5)
    -- A plan reads no event after its instant, so the term holds the later loop.
    loopFrom d = naming (Term (Piecewise (ends 5) (Rising [Piece (january d) (bare "a")])))

    besides = once &. beside (ends 10)
    beside b = on "b" 1 b &. on "goal" 1 (allOf (bare <$> "a" :| ["b"]))
    -- With the todo done, the goal is at 0.8.
    holding = once &. costs "a" (january 3) "b" 0.5 &. sees "b" (january 3) 0.4 [("a", 0.5)]

    recurs = Term (Recur "a" (january 1) (ends 5) (ends 5))
    ends d = decay 0.8 0.1 (january d) 2
    record = Authored "Note" (january 1) "text" (OrNone Nothing) mempty (OrBlank Nothing)
      mempty mempty Nothing (OrEmpty [SubTodo "one" False]) mempty
    from = on "a"
    on x d = spec x (january d)

january :: Integer -> Time
january d = clock 1 d 0

-- | The price of each todo on a day, or its level where it has no price.
worth :: Text -> (Dag -> Dag) -> Integer -> [(Text, String)] -> Check
worth what writes now = list what (writes genesis) (january now)

-- | The deadlines of the todo @a@ on a day, and what the todo reads then.
reads' :: Text -> (Dag -> Dag) -> Integer -> [Integer] -> String -> Check
reads' what writes now deadlines want =
  expect what (january <$> deadlines, want) (sort (foldMap ending (M.lookup a (works plan))), said (level o at M.empty a at))
  where
    a = (Just (nameOf root), "a")
    at = january now
    plan = goals limitByDefault M.empty (writes genesis) (Moment at everything)
    o = objective plan a
    ending = \case { Waiting cs -> [end' | Falls end' _ <- cs]; GivenUp _ -> []; Complete -> [] }
    said :: Value -> String
    said = maybe "no value" (\x -> printf "%.3f" (fromRational x :: Double))
