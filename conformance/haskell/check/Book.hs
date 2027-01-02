-- | The worked examples of @docs/book/@, chapters 2, 3 and 5: the numbers of
-- the lists that a reader sees there (SPEC §7.6). No vector file holds a price
-- or the level of a plan, so these are the numbers that a text of the
-- repository states.
module Book (examples, clock, genesis, root, write, spec, costs, sees, decay, allOf, bare, list) where

import Control.Applicative ((<|>))
import Data.List.NonEmpty (NonEmpty (..))
import qualified Data.Map as M
import Data.Maybe (mapMaybe)
import Data.Text (Text)
import qualified Data.Text as T
import Text.Printf (printf)

import Body (limitByDefault)
import Dag (Dag)
import Event
  ( Cancelled (..), Completed (..), CostRevised (..), Created (..), Event, GoalRead (..), Leaves, Over (..), SpecRevised (..)
  , about )
import Flow
import Fold (Moment (..))
import Goals
import Literal
import Hex
import Object (Genesis (..), Object, nameOf)
import Plan (Account (whole), Objective (tree), account, level)
import Standing (everything)
import Store
import Term
import Todo (todos)
import Vector (Check, expect)

examples :: Check
examples = concat
  [ list "chapter 2, 2 March" kitchen (clock 3 2 0) [("cooking", "0.400")]
  , unexplained "chapter 2, 2 March" kitchen (clock 3 2 0) "0.375"
  , list "chapter 2, 3 March" lampDone (clock 3 3 0) [("cooking", "0.500")]
  , list "chapter 2, 4 March" bothDone (clock 3 4 0) [("cooking", "0.625")]
  , list "chapter 2, a lack that she knew" drawer (clock 3 5 0) [("cooking", "0.625")]
  , unexplained "chapter 2, a lack that she knew" drawer (clock 3 5 0) "0.250"
  , list "chapter 2, a lack that is new" oven (clock 3 6 0) [("cooking", "0.500")]
  , list "chapter 2, nobody will do it" given (clock 3 7 0) [("cooking", "0.500")]
  , unexplained "chapter 2, nobody will do it" given (clock 3 7 0) "0.375"
  , list "chapter 2, there was no fault" noFault (clock 3 7 0) [("cooking", "0.600")]
  , unexplained "chapter 2, there was no fault" noFault (clock 3 7 0) "0.250"
  , list "chapter 3, three members" recipes may4
      [("ready", "0.197"), ("manual", "0.213"), ("code", "1.000"), ("tests", "1.000")]
  , list "chapter 3, with links" linked may4
      [("write", "0.246"), ("tests", "1.000"), ("polish", "1.000"), ("code", "0.900"), ("manual", "0.150"), ("ready", "0.197")]
  , list "chapter 3, 5 May" written (clock 5 5 0)
      [("manual", "0.866"), ("tests", "0.981"), ("polish", "0.986"), ("code", "0.900"), ("ready", "0.803")]
  , list "chapter 3, a fourth member" (icon id) (clock 5 5 10)
      [("ready", "0.071"), ("icon", "0.085"), ("manual", "1.000"), ("tests", "1.000"), ("code", "0.900"), ("polish", "1.000")]
  , list "chapter 3, an offset" (icon (Term . Offset 0.7)) (clock 5 5 10)
      [("ready", "0.776"), ("manual", "0.919"), ("icon", "0.929"), ("tests", "0.988"), ("code", "0.900"), ("polish", "0.991")]
  , list "chapter 5, 16 February" march (clock 2 16 0)
      [("chidi", "0.559"), ("bill", "0.893"), ("shelf", "0.990"), ("coupon", "1.000"), ("home", "0.473")]
  , list "chapter 5, 2 March" march (clock 3 2 0)
      [("bill", "0.289"), ("chidi", "0.980"), ("shelf", "0.999"), ("coupon", "1.000"), ("home", "0.316")]
  , list "chapter 5, 3 March" (march & finish "bill" (clock 3 2 10)) (clock 3 3 0)
      [("chidi", "0.544"), ("shelf", "0.991"), ("coupon", "0.998"), ("home", "0.461")]
  , list "chapter 5, a forgotten bill" forgotten (clock 3 10 0)
      [("bill", "0.075"), ("shelf", "1.000"), ("home", "0.059")]
  , list "chapter 5, a new last day" (forgotten & revise "bill" (clock 3 10 0) (decay 0.5 0.05 (clock 3 17 17) 7)) (clock 3 10 0)
      [("bill", "0.503"), ("shelf", "0.915"), ("home", "0.786")]
  ]
  where
    kitchen = genesis
      & spec "cooking" monday (flat 0.4)
      & costs "lamp" monday "cooking" 0.8 & sees "cooking" monday 0.4 [("lamp", 0.8)]
      & costs "tap" monday "cooking" 0.8 & sees "cooking" monday 0.4 [("lamp", 0.8), ("tap", 0.8)]
    monday = clock 3 2 0
    lampDone = kitchen & finish "lamp" (clock 3 3 0)
    bothDone = lampDone & finish "tap" (clock 3 4 0)
    -- The level stays at 0.625, which is 0.75 with the drawer.
    drawer = bothDone
      & costs "drawer" (clock 3 5 0) "cooking" (0.625 / 0.75)
      & sees "cooking" (clock 3 5 0) 0.625 [("drawer", 0.625 / 0.75)]
    oven = drawer & costs "oven" (clock 3 6 0) "cooking" 0.8
    given = oven & write (about "drawer" (clock 3 7 0) "ada" Cancelled)
    noFault = given & write (about "drawer" (clock 3 7 0) "ada" (CostRevised "cooking" 1))
    may4 = clock 5 4 0
    recipes = genesis
      & spec "code" may4 (flat 0.9)
      & spec "tests" may4 (flat 0.9)
      & spec "manual" may4 (flat 0.15)
      & spec "ready" may4 (allOf three)
    three = bare <$> "code" :| ["tests", "manual"]
    linked = recipes
      & costs "write" may4 "manual" (0.15 / 0.7) & sees "manual" may4 0.15 [("write", 0.15 / 0.7)]
      & costs "polish" may4 "code" (0.9 / 0.97) & sees "code" may4 0.9 [("polish", 0.9 / 0.97)]
    written = linked & finish "write" (clock 5 5 0)
    icon change = written
      & spec "icon" (clock 5 5 10) (flat 0.05)
      & revise "ready" (clock 5 5 10) (allOf (three <> pure (change (bare "icon"))))
    february = clock 2 2 0
    march = genesis
      & spec "bill" february (decay 0.6 0.05 (clock 3 3 17) 5)
      & spec "coupon" february (decay 0.9 0.85 (clock 3 4 17) 3)
      & spec "chidi" february (Term (Curve (Rising falling)))
      & spec "shelf" february (flat 0.7)
      & spec "home" february (allOf (bare <$> "bill" :| ["coupon", "chidi", "shelf"]))
    forgotten = genesis
      & spec "bill" february (decay 0.6 0.05 (clock 3 3 17) 5)
      & spec "shelf" february (flat 0.7)
      & spec "home" february (allOf (bare <$> "bill" :| ["shelf"]))
    falling = CurvePoint february 0.35 "" :| [CurvePoint (clock 12 31 0) 0.15 ""]

clock :: Integer -> Integer -> Integer -> Time
clock m d h = fromCivil (2026, m, d) + h * hour

genesis :: Dag
genesis = M.singleton (nameOf root) root

root :: Object
root = Is (Genesis "book" (Hex (T.replicate 32 "0")))

write :: Event -> Dag -> Dag
write e dag = either (const dag) id (wrote dag (append todos (nameOf root) e))

spec :: Text -> Time -> Term -> Dag -> Dag
spec x t f = revise x t f &. create x t

create :: Text -> Time -> Dag -> Dag
create x t = write (about x t "ada" (Created x))

revise :: Text -> Time -> Term -> Dag -> Dag
revise x t f = write (about x t "ada" (SpecRevised f))

-- | A new todo, and what it leaves of a goal while it is not done.
costs :: Text -> Time -> TodoId -> Leaves -> Dag -> Dag
costs x t y left = create x t &. write (about x t "ada" (CostRevised y left))

-- | What somebody sees of a goal, while each todo leaves of it what is given.
sees :: Text -> Time -> Unit -> [(Text, Leaves)] -> Dag -> Dag
sees y t level' over' = write (about y t "ada" (GoalRead (flat level') (Over (M.fromList over'))))

-- | A decay that ends at an instant, with a lead-up in days.
decay :: Start -> Unit -> Time -> Integer -> Term
decay start' end' ends days = Term (Decay start' end' ends (LeadUp (Length (days * day))) Nothing)

allOf :: NonEmpty Term -> Term
allOf ms = Term (Mean (Member 1 <$> ms) (-4))

bare :: TodoId -> Term
bare = Term . Ref

finish :: Text -> Time -> Dag -> Dag
finish x t = write (about x t "ada" Completed)

-- | A list of the book: the price of each todo in it, or its level where it has
-- no price.
list :: Text -> Dag -> Time -> [(Text, String)] -> Check
list what dag now want = expect what (M.fromList want) (M.fromList (mapMaybe number want))
  where
    plan = goals limitByDefault M.empty dag (Moment now everything)
    prices = M.mapKeys snd (pricesByRoot 0.5 plan now)
    number (x, _) = (,) x . shown <$> (M.lookup x prices <|> levelOf (Just (nameOf root), x))
    shown n = printf "%.3f" (fromRational n :: Double)
    levelOf n = let o = objective plan n in tree o (level o now M.empty) now

-- | What no todo explains of the kitchen.
unexplained :: Text -> Dag -> Time -> String -> Check
unexplained what dag now want = expect (what <> ", what no todo explains") (Just want) (shown <$> account o now M.empty n now)
  where
    n = (Just (nameOf root), "cooking")
    o = objective (goals limitByDefault M.empty dag (Moment now everything)) n
    shown a = printf "%.3f" (fromRational (1 - whole a) :: Double)
