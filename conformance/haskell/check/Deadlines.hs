-- | The worked examples of a missed deadline (SPEC §7.6): which deadline a todo
-- has after its spec changed, and what a missed todo reads and is worth. No
-- vector file holds a course or a price.
module Deadlines (examples) where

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
  [ reads' "moved once"                           once      12 (Just 10) "missed 0.100"
  , reads' "moved once, before the new end"       once      6  (Just 10) "ongoing 0.980"
  , reads' "moved twice, before the last end"     twice     12 (Just 15) "ongoing 0.980"
  , reads' "moved twice"                          twice     16 (Just 15) "missed 0.100"
  , reads' "moved after it had passed"            late      8  (Just 10) "ongoing 0.800"
  , reads' "moved late, and the new end passed"   late      11 (Just 10) "missed 0.100"
  , reads' "moved to an end that had passed"      tooLate   13 (Just 10) "missed 0.100"
  , reads' "taken away"                           takenAway 12 Nothing   "ongoing 0.400"
  , reads' "revised to a recurring term"          recurring 12 Nothing   "ongoing 0.100"
  , reads' "a sub-todo beside the decay"          divided   12 Nothing   "ongoing 0.550"

  , reads' "a reference to a recurring todo"      (naming recurs)   12 Nothing  "ongoing 0.100"
  , reads' "a reference to a decay that ended"    (naming (ends 5)) 12 (Just 5) "missed 0.100"
  , reads' "a reference that was on a loop"       (loopUntil 3)     12 (Just 5) "missed 0.100"
  , reads' "a reference, a loop after the end"    (loopFrom 7)      2  (Just 5) "ongoing 0.980"
  , reads' "a reference, a loop before the end"   (loopFrom 4)      2  Nothing  "ongoing 0.980"
  , reads' "a reference, on a loop now"           (loopFrom 7)      8  Nothing  "ongoing, no value"

  , worth "moved once, beside a todo with that end" besides 9  [("a", "0.844"), ("b", "0.844")]
  , worth "moved once, beside it, both missed"      besides 12 [("a", "1.000"), ("b", "1.000")]
  , worth "a group before a miss of no value"       silent  4  [("goal", "0.500")]
  , worth "a group after a miss of no value"        silent  6  [("goal", "0.500"), ("a", "1.000")]
  ]
  where
    once = from 1 (ends 5) &. from 3 (ends 10)
    twice = once &. from 4 (ends 15)
    late = from 1 (ends 5) &. from 7 (ends 10)
    tooLate = from 1 (flat 0.4) &. from 12 (ends 10)
    takenAway = from 1 (ends 5) &. from 3 (flat 0.4)
    recurring = from 1 (ends 5) &. from 3 recurs
    divided = from 1 (ends 5) &. write (about "a" (january 1) "ada" record)
    naming f = from 1 (bare "d") &. on "d" 1 f
    loopUntil d = naming (bare "a") &. on "d" d (ends 5)
    -- A plan reads no event after its instant, so the term holds the later loop.
    loopFrom d = naming (Term (Piecewise (ends 5) (Rising [Piece (january d) (bare "a")])))

    besides = once &. beside (ends 10)
    silent = beside (flat 0.5)
      &. create "a" (january 1)
      &. write (about "a" (january 1) "ada" (EffectsRevised caps))
    beside b = on "b" 1 b &. on "goal" 1 (allOf (bare <$> "a" :| ["b"]))
    caps = Due (january 5) (M.singleton "c" (Outcome (Move (AtMost 0.5) 1) 0.5))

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

-- | The deadline of the todo @a@ on a day, and what the todo reads then.
reads' :: Text -> (Dag -> Dag) -> Integer -> Maybe Integer -> String -> Check
reads' what writes now deadline want =
  expect what (Just (january <$> deadline, want)) (seen . (.course) <$> M.lookup a (facts plan))
  where
    a = (Just (nameOf root), "a")
    plan = goals limitByDefault M.empty (writes genesis) (Moment (january now) everything)
    seen c = (deadlineOf c, said (answer c (january now)))
    deadlineOf = \case { Lasting _ -> Nothing; Missable _ end' -> Just end' }
    said = \case { Ongoing x -> "ongoing" ++ number x; Missed x -> "missed" ++ number x }
    number :: Value -> String
    number = maybe ", no value" (\x -> printf " %.3f" (fromRational x :: Double))
