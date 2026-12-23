-- | @view/*.py@ and @absent/view.py@ (SPEC §6, item 7): the entry of each todo.
module Views (viewFile) where

import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Body (limitByDefault)
import Env
import Explain (isoText)
import Fold
import Folds (as, sealed)
import Form (printed)
import Literal
import Standing
import Terms (near)
import Term (term)
import Vector
import View

viewFile :: Literal -> Check
viewFile file = check "a view" (row "View" (do
  _ <- get "policy" str
  untrusted <- get "untrusted" (listOf str)
  cases <- get "cases" (listOf (viewCase (reference untrusted)))
  pure (concat cases)) file) id

viewCase :: Policy -> Literal -> Either Why Check
viewCase who = row "ViewCase" $ do
  seed <- get "seed" int
  prints <- get "events" (listOf str)
  instants <- get "instants" (listOf (row "Asked" ((,) <$> get "at" Vector.time <*> get "entries" (listOf entryRow))))
  pure $ check (render (Int seed)) (sealed prints) $ \dag ->
    concat [ expect name (map fst rows) (map (snd . node) got) ++ concat (zipWith (\(_, agrees) e -> agrees name e) rows got)
           | (at, rows) <- instants
           , let name = T.concat [render (Int seed), " at ", render (DateTime at)]
                 got = entries limitByDefault M.empty dag (Moment at who) ]

-- | A row is the id of its todo, and the comparison of the rest with an entry.
entryRow :: Literal -> Either Why (Text, Text -> Entry -> Check)
entryRow = row "Row" $ do
  x <- get "todo" str
  state <- (,) <$> get "state" str <*> get "at" str
  claimed <- get "claimed" str
  number <- get "value" raw
  doubtful <- get "unconfirmed" bool
  conflicts' <- get "conflicts" (listOf raw)
  record <- get "content" (optional str)
  spec <- get "spec" (as term)
  names <- get "stream" (listOf str)
  pure (x, \name e ->
    let place = name <> ", " <> x <> ": " in concat
      [ expect (place <> "state") [state] [(kindOf b, since b) | b <- outcome e]
      , expect (place <> "claimed") [claimed] (maybe [""] (map (wordOf . kindOf)) (claim e))
      , case (number, value e) of
          (None, Unlinked _) -> holds (place <> "value") True
          (Str "absent", Reads v _) -> near (place <> "value") Nothing v
          (_, Reads v _) | Right n <- num number -> near (place <> "value") (Just n) v
          (want, got) -> expect (place <> "value") (T.pack (show want)) (T.pack (show got))
      , expect (place <> "unconfirmed") doubtful (or [refusesClaim (confidence e), unconfirmed (confidence e)])
      , expect (place <> "conflicts") (length conflicts') (length (conflicting e))
      , expect (place <> "content") (maybe [] pure record) (content e)
      , expect (place <> "spec") (printed term spec) (printed term (function e))
      , expect (place <> "stream") names (stream e) ])

-- | A row writes no word for a claim that the todo is open, so its @claimed@
-- does not tell that claim from no claim.
wordOf :: Text -> Text
wordOf kind = if kind == "open" then "" else kind

since :: Binding -> Text
since = \case
  StillOpen -> ""
  Done s -> said s
  Dropped s -> said s
  where said = T.map (\c -> if c == 'T' then ' ' else c) . isoText
