{-# LANGUAGE NoFieldSelectors #-}
-- | @fpl.py@, @axis.py@, @recur.py@ and @series.py@ (SPEC §7 and §7.3): what
-- a term means.
module Terms
  ( Fpl (..), FplCase (..), Sample (..)
  , fpl, axis, recurs, knots, samples, agree
  ) where

import qualified Data.Map as M
import Data.Text (Text)
import GHC.Generics (Generic)

import Chain (normalize)
import Env
import Explain
import Fold hiding (below)
import Folds (chain)
import Form
import Literal
import Meaning (Value, meaning)
import Series
import Standing
import Term (Closed)
import Todo
import Vector

-- | The value of a term at an instant.
data Sample = Sample { now :: Time, value :: Maybe Double } deriving (Generic, Written)

samples :: Text -> [Sample] -> (Time -> Value) -> Check
samples name given f = concat [near (at name now) want (f now) | Sample now want <- given]

at :: Text -> Time -> Text
at name t = name <> " at " <> render (DateTime t)

-- * Values, normal forms and explanations

newtype Fpl = Fpl { terms :: [FplCase] } deriving (Generic) deriving anyclass (Written)

data FplCase = FplCase
  { seed :: Count
  , term :: Print Closed
  , normalized :: Print Closed
  , env :: [State]
  , samples :: [Sample]
  , explainAt :: Time
  , explain :: Node
  } deriving (Generic, Written)

fpl :: Literal -> Check
fpl = rows @Fpl "fpl.py" \file -> concatMap fplCase file.terms

fplCase :: FplCase -> Check
fplCase FplCase { seed, term = Print t, normalized = Print normal, env = states, samples = given, explainAt, explain = node } =
  concat
    [ expect (name <> ": normalized") normal (normalize t)
    , samples (name <> ": value") given (meaning env t)
    , samples (name <> ": value of the normal form") given (meaning env normal)
    , agree (name <> ": explain") (explained node) (explain env explainAt t)
    ]
  where
    name = printed form seed
    env = statesOf states

-- | A node of an explanation, and the terms below it.
data Node = Node { kind :: Text, value :: Maybe Double, notes :: [NoteEntry], terms :: [Node] }
  deriving (Generic, Written)

data NoteEntry = NoteEntry { key :: Text, note :: NoteValue } deriving (Generic, Written)

data NoteValue = One' { value :: Literal } | Many' { values :: [Literal] } | Maps { maps :: [Fields'] }
  deriving (Generic, Written)

newtype Fields' = Fields' { pairs :: [Pair] } deriving (Generic) deriving anyclass (Written)

data Pair = Pair { key :: Text, value :: Literal } deriving (Generic, Written)

explained :: Node -> Explained
explained node = Explained node.kind (toRational <$> node.value)
  [(entry.key, note entry.note) | entry <- node.notes]
  (map explained node.terms)
  where
    note = \case
      One' x -> One x
      Many' xs -> Many xs
      Maps rows -> Rows [[(pair.key, pair.value) | pair <- row.pairs] | row <- rows]

-- | Two explanations agree where their numbers agree within 1e-9.
agree :: Text -> Explained -> Explained -> Check
agree name want got
  | outline want /= outline got = expect name want got
  | otherwise = concat
      [ near name (fromRational <$> want.worth) got.worth
      , concat
          [ if same a b then holds key True else expect (name <> "." <> key) a b
          | ((key, a), (_, b)) <- zip want.notes got.notes ]
      , concat (zipWith (agree (name <> " > " <> want.kind)) want.below got.below)
      ]
  where
    outline e = (e.kind, map fst e.notes, length e.below)
    same = \cases
      (One x) (One y) -> close x y
      (Many xs) (Many ys) -> length xs == length ys && and (zipWith close xs ys)
      a b -> a == b
    close = \cases
      (Float m) (Float n) -> abs (m - n) <= 1e-9
      x y -> x == y

-- * The time axis

newtype Axis = Axis { cases :: [AxisCase] } deriving (Generic) deriving anyclass (Written)

data AxisCase = AxisCase { why :: Text, term :: Print Closed, samples :: [Sample] }
  deriving (Generic, Written)

axis :: Literal -> Check
axis = rows @Axis "axis.py" \file -> concat
  [samples why given (meaning nothingBound t) | AxisCase why (Print t) given <- file.cases]

-- * Terms that read a log

data Recurs = Recurs
  { untrusted :: [Text]
  , events :: [Print Literal]
  , at :: Time
  , cases :: [RecurCase]
  } deriving (Generic, Written)

data RecurCase = RecurCase { term :: Print Closed, samples :: [Sample] } deriving (Generic, Written)

recurs :: Literal -> Check
recurs = rows @Recurs "recur.py" \file ->
  check "events" (chain [e | Print e <- file.events]) \l ->
    let (home, _) = fst (M.findMin l.streams)
        env = environment l (Moment file.at (reference file.untrusted)) home
     in concat [samples (printed form t) given (meaning env t) | RecurCase (Print t) given <- file.cases]

-- * Series

newtype Series = Series { series :: [SeriesCase] } deriving (Generic) deriving anyclass (Written)

data SeriesCase = SeriesCase
  { seed :: Count
  , term :: Print Closed
  , from :: Time
  , to :: Time
  , exact :: Bool
  , knots :: [Knot]
  } deriving (Generic, Written)

data Knot = Knot { at :: Time, value :: Maybe Double } deriving (Generic, Written)

-- | A series against its knots: the same instants, and a value at each.
knots :: Literal -> Check
knots = rows @Series "series.py" \file -> concatMap seriesCase file.series

seriesCase :: SeriesCase -> Check
seriesCase SeriesCase { seed, term = Print t, from, to, exact = given, knots = wanted } = concat
  [ expect (name <> ": exact") given (exact t)
  , expect (name <> ": instants") [t' | Knot t' _ <- wanted] (map fst got)
  , concat [near (at name t') want x | (Knot t' want, (_, x)) <- zip wanted got]
  ]
  where
    name = printed form seed
    got = series (meaning nothingBound t) t from to
