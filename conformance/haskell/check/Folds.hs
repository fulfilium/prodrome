-- | @folds.py@ (SPEC §6.1 to §6.5), and the readings of the effects and of
-- the entries: @effects.py@ and @entries.py@.
module Folds (folds, effectsFile, entriesFile, group, chain, sealed, boundRow, as) where

import qualified Data.Map as M
import Data.List (nub, sort)
import Data.Text (Text)
import qualified Data.Text as T

import Dag (Dag)
import Env
import Event hiding (bound)
import Fold
import Form (Form (..), parsed, printed)
import Literal
import Object (Object (Change, Genesis, Sealed), nameOf)
import Standing
import Term (Term, absent, term)
import Todo
import Vector

-- | The log of a chain of legacy objects, each on the one before.
chain :: [Text] -> Either Why Todos
chain prints = sealed prints >>= readLog todos

-- | A legacy chain, with one object for each event.
sealed :: [Text] -> Either Why Dag
sealed prints = do
  literals <- traverse parse prints
  let objects = drop 1 (scanl (\(before, _) e -> let o = Sealed before e in (Just (nameOf o), o)) (Nothing, undefined) literals)
  pure (M.fromList [(name, o) | (Just name, o) <- objects])

folds :: Literal -> Check
folds file = check "folds.py" (row "Folds" (get "logs" (listOf foldCase)) file) concat

foldCase :: Literal -> Either Why Check
foldCase = row "FoldCase" $ do
  seed <- get "seed" int
  untrusted <- get "untrusted" (listOf str)
  prints <- get "events" (listOf str)
  t <- get "at" Vector.time
  env <- get "env" (listOf boundRow)
  spec' <- get "specs" (listOf specRow)
  content <- get "content" (listOf (row "Content" ((,) <$> get "todo" str <*> get "event" (as event))))
  flat' <- get "flatten" (listOf specRow)
  past <- get "history_at" (listOf boundRow)
  pure $ check (render (Int seed)) (chain prints) $ \l ->
    let m = Moment t (reference untrusted)
        entities = M.keys (streams l)
        each :: (Entity -> [a]) -> [(Text, a)]
        each f = [(todo', a) | x@(_, todo') <- entities, a <- f x]
        found = each (\(g, x) -> bindings (environment l m g) x)
    in concat
      [ expect "env" env found
      , expect "specs" spec' (each (specs l m))
      , expect "content" content (each (\x -> candidates l m x Content))
      , expect "flatten" flat' (filter ((/= absent) . snd) (each (\x -> [flatten l m x])))
      , expect "history" past found
      ]


specRow :: Literal -> Either Why (Text, Term)
specRow = row "Spec" ((,) <$> get "todo" str <*> get "term" (as term))

-- | A value of the file that is held as its print.
as :: Form a -> Literal -> Either Why a
as form x = do
  given <- str x
  a <- parsed form given
  if printed form a == given then Right a else Left ("the print differs: " <> given <> " and " <> printed form a)

-- | A row of an environment: a todo and one candidate of its state.
boundRow :: Literal -> Either Why (Text, Binding)
boundRow = \case
  x@(Apply "Open" _) -> row "Open" ((\t -> (t, StillOpen)) <$> get "todo" str) x
  x -> row "Bound" (do
    t <- get "todo" str
    kind' <- get "kind" str
    make <- pure (if kind' == "Completed" then Done else Dropped)
    (\i -> (t, make i)) <$> get "at" Vector.time) x

effectsFile :: Literal -> Check
effectsFile = printsAndFolds "Effects" "Effect" $ \l m x -> map (printed effects) (effectsOf l m x)

entriesFile :: Literal -> Check
entriesFile = printsAndFolds "Entry" "Entry" $ \l m x ->
  [ T.concat ["Entry(id=", render (Str (entry e)), ", kind=", render (write entryKind (sort_ e)), ", words=", render (Str (saying e)), ")"]
  | e <- entriesOf l m x ]

-- | A file of prints, each with its canonical print or a word of its refusal,
-- and of folds over changes that name their deps by position. The file sorts
-- the prints of the candidates.
printsAndFolds :: Text -> Text -> (Todos -> Moment -> Entity -> [Text]) -> Literal -> Check
printsAndFolds whole name answer file = check whole (row (whole <> "Vectors") ((++) <$> get "prints" (listOf printRow) <*> get "folds" (listOf foldRow)) file) concat
  where
    printRow = row (name <> "Print") $ do
      why <- get "why" str
      given <- get "text" str
      canonical <- get "canonical" (optional str)
      says <- get "says" (optional str)
      pure $ case (parsed event given, says) of
        (Left refusal, Just part) -> holds (T.concat [why, ": ", refusal, " names ", part]) (part `T.isInfixOf` refusal)
        (Right e, Nothing) -> expect why canonical (Just (printed event e))
        (Left _, Nothing) -> expect why canonical Nothing
        (Right e, Just part) -> holds (T.concat [why, ": ", printed event e, " is refused with ", part]) False
    foldRow = row (name <> "Fold") $ do
      why <- get "why" str
      writes <- get "events" (listOf (row (name <> "Write") ((,) <$> get "event" raw' <*> get "deps" (listOf int))))
      t <- get "at" Vector.time
      wanted <- get "candidates" (listOf str)
      pure $ check why (group writes) $ \(g, l) -> expect "candidates" wanted (sort (answer l (Moment t everything) (g, "alpha")))
    raw' x = str x >>= parse

-- | One prodrome of changes, each naming its deps by their positions.
group :: [(Literal, [Integer])] -> Either Why (Text, Todos)
group writes = (,) root <$> readLog todos (M.fromList ((root, genesis') : named))
  where
    genesis' = Genesis "" (T.replicate 32 "0")
    root = nameOf genesis'
    named = [(nameOf c, c) | (e, ds) <- writes, let c = Change root (sort (nub [fst (named !! fromInteger d) | d <- ds])) e]
