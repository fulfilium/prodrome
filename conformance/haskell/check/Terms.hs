-- | @fpl.py@, @axis.py@ and @recur.py@ (SPEC §7 and §7.3): what a term means.
module Terms (fpl, fplSamples, axisFile, recurs, seriesFile, near, agree, sampleRow, envRow) where

import qualified Data.Map as M
import Data.Text (Text)

import Chain (normalize)
import Env
import Explain
import Fold hiding (below)
import Folds
import Form (Written (form), printed)
import Literal
import Meaning
import Series
import Standing
import Term (Closed, term)
import Todo
import Vector

fpl :: Literal -> Check
fpl file = check "fpl.py" (row "Fpl" (get "terms" (listOf fplCase)) file) concat

fplCase :: Literal -> Either Why Check
fplCase = row "FplCase" $ do
  seed <- get "seed" int
  t <- get "term" (as form)
  normal <- get "normalized" (as form)
  env <- envRow <$> get "env" (listOf boundRow)
  given <- get "samples" (listOf sampleRow)
  at <- get "explain_at" Vector.time
  explained <- get "explain" explainedRow
  let name = render (Int seed)
  pure $ expect (name <> ": normalized") normal (normalize t)
    ++ values (name <> ": value") given (meaning env t)
    ++ values (name <> ": value of the normal form") given (meaning env normal)
    ++ agree (name <> ": explain") explained (explain env at t)

-- | Each term of the file, with the instants of its samples.
fplSamples :: Literal -> Either Why [(Closed, [Time])]
fplSamples = row "Fpl" (get "terms" (listOf (row "FplCase" (do
  _ <- (,,,,) <$> get "seed" raw <*> get "normalized" raw <*> get "env" raw <*> get "explain_at" raw <*> get "explain" raw
  (,) <$> get "term" (as form) <*> (map fst <$> get "samples" (listOf sampleRow))))))

-- | The environment of a list of candidates.
envRow :: [(Text, Binding)] -> Env
envRow rows = nothingBound { bindings = \t -> [b | (t', b) <- rows, t == t'] }

axisFile :: Literal -> Check
axisFile file = check "axis.py" (row "Axis" (get "cases" (listOf (row "AxisCase" $ do
  why <- get "why" str
  t <- get "term" (as term)
  given <- get "samples" (listOf sampleRow)
  pure (values why given (meaning nothingBound t))))) file) concat

recurs :: Literal -> Check
recurs = \file -> check "recur.py" (row "Recurs" (do
  untrusted <- get "untrusted" (listOf str)
  prints <- get "events" (listOf str)
  at <- get "at" Vector.time
  cases <- get "cases" (listOf (row "RecurCase" ((,) <$> get "term" (as term) <*> get "samples" (listOf sampleRow))))
  pure $ check "events" (chain prints) $ \l ->
    let env = environment l (Moment at (reference untrusted)) (fst (fst (M.findMin (streams l))))
     in concat [values (printed term t) given (meaning env t) | (t, given) <- cases]) file) id

-- | A series against its knots: the same instants, and a value at each.
seriesFile :: Literal -> Check
seriesFile file = check "series.py" (row "Series" (get "series" (listOf (row "SeriesCase" (do
  seed <- get "seed" int
  t <- normalize <$> get "term" (as form)
  start <- get "from" Vector.time
  end <- get "to" Vector.time
  given <- get "exact" bool
  knots <- get "knots" (listOf (row "Knot" ((,) <$> get "at" Vector.time <*> get "value" (optional num))))
  let name = render (Int seed)
      got = series (meaning nothingBound t) t start end
  pure (expect (name <> ": exact") given (exact t)
    ++ expect (name <> ": instants") (map fst knots) (map fst got)
    ++ concat [near (name <> " at " <> render (DateTime i)) want x | ((i, want), (_, x)) <- zip knots got]))))) file) concat

sampleRow :: Literal -> Either Why (Time, Maybe Double)
sampleRow = row "Sample" ((,) <$> get "now" Vector.time <*> get "value" (optional num))

values :: Text -> [(Time, Maybe Double)] -> (Time -> Value) -> Check
values name given f = concat [near (name <> " at " <> render (DateTime at)) want (f at) | (at, want) <- given]

-- | SPEC §9: a value agrees within 1e-9.
near :: Text -> Maybe Double -> Value -> Check
near name want got = case (want, got) of
  (Just x, Just y) | abs (toRational x - y) <= 1e-9 -> holds name True
  _ -> expect name want (fromRational <$> got)

explainedRow :: Literal -> Either Why Explained
explainedRow = row "Node" $ Explained <$> get "kind" str <*> get "value" (optional (fmap toRational . num))
  <*> get "notes" (listOf (row "NoteEntry" ((,) <$> get "key" str <*> get "note" note))) <*> get "terms" (listOf explainedRow)
  where
    note x = case x of
      Apply "One" _ -> row "One" (One <$> get "value" raw) x
      Apply "Many" _ -> row "Many" (Many <$> get "values" (listOf raw)) x
      _ -> row "Maps" (Rows <$> get "maps" (listOf (row "Fields" (get "pairs" (listOf (row "Pair" ((,) <$> get "key" str <*> get "value" raw))))))) x

-- | Two explanations agree where their numbers agree within 1e-9.
agree :: Text -> Explained -> Explained -> Check
agree name want got
  | (kind want, map fst (notes want), length (below want)) /= (kind got, map fst (notes got), length (below got)) = expect name want got
  | otherwise = near name (fromRational <$> worth want) (worth got)
      ++ concat [if same a b then holds key True else expect (name <> "." <> key) a b | ((key, a), (_, b)) <- zip (notes want) (notes got)]
      ++ concat (zipWith (agree (name <> " > " <> kind want)) (below want) (below got))
  where
    same a b = case (a, b) of
      (One x, One y) -> close x y
      (Many xs, Many ys) -> length xs == length ys && and (zipWith close xs ys)
      _ -> a == b
    close x y = case (x, y) of (Float m, Float n) -> abs (m - n) <= 1e-9; _ -> x == y
