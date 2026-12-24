-- | The worked examples of @docs/book/@, chapters 2, 3 and 5: the numbers of
-- the lists that a reader sees there (SPEC §7.6). No vector file holds a price
-- or the level of a plan, so these are the numbers that a text of the
-- repository states.
module Book (examples, clock, genesis, root, write, spec, create, decay, allOf, bare, list) where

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
  ( Bound (..), Completed (..), Created (..), Effects (Open), EffectsRevised (..), Event, Move (Move), Portion
  , SpecRevised (..), about )
import Flow
import Fold (Moment (..))
import Goals
import Literal
import Hex
import Object (Genesis (..), Object, nameOf)
import Plan (Objective (tree), level)
import Standing (everything)
import Store
import Term
import Todo (todos)
import Vector (Check, expect)

examples :: Check
examples = concat
  [ list "chapter 2, 2 March" kitchen (clock 3 2 0) [("cooking", "0.400")]
  , list "chapter 2, 3 March" lampDone (clock 3 3 0) [("cooking", "0.700")]
  , list "chapter 2, 4 March" (lampDone & finish "tap" (clock 3 4 0)) (clock 3 4 0) [("cooking", "0.850")]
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
  ]
  where
    kitchen = genesis
      & spec "cooking" monday (flat 0.4)
      & closes "lamp" monday "cooking" 0.5
      & closes "tap" monday "cooking" 0.5
    monday = clock 3 2 0
    lampDone = kitchen & finish "lamp" (clock 3 3 0)
    may4 = clock 5 4 0
    recipes = genesis
      & spec "code" may4 (flat 0.9)
      & spec "tests" may4 (flat 0.9)
      & spec "manual" may4 (flat 0.15)
      & spec "ready" may4 (allOf three)
    three = bare <$> "code" :| ["tests", "manual"]
    linked = recipes
      & closes "write" may4 "manual" ((0.7 - 0.15) / (1 - 0.15))
      & closes "polish" may4 "code" ((0.97 - 0.9) / (1 - 0.9))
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

-- | A todo that closes a share of the missing part of another.
closes :: Text -> Time -> Text -> Portion -> Dag -> Dag
closes x t y share = write (about x t "ada" (EffectsRevised effects)) &. create x t
  where effects = Open (M.singleton y (Move (Closes share) 1))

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
    levelOf n = let o = objective plan n in tree o (level o now M.empty (\_ _ -> 1)) now
