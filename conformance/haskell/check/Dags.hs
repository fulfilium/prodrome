-- | @dag.py@: the graph of generated stores in the legacy envelopes.
module Dags (dags, objectRow, stored, later) where

import qualified Data.Map as M
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)

import Dag
import Env
import Fold
import Folds
import Form
import Literal
import Object
import Standing
import Todo
import Vector
import Verify (Entry (Bytes), Files, says, verify)

dags :: Literal -> Check
dags file = check "dag.py" (row "Dags" (get "dags" (listOf dagCase)) file) concat

dagCase :: Literal -> Either Why Check
dagCase = row "DagCase" $ do
  seed <- get "seed" int
  objects <- get "objects" (listOf objectRow)
  wantTips <- get "tips" (listOf str)
  wantLinear <- get "linearisation" (listOf str)
  wantParents <- get "parents" (listOf (row "Parents" ((,) <$> get "name" str <*> get "parents" (listOf str))))
  verdict <- get "verify" (listOf str)
  env <- get "env" (listOf boundRow)
  conflicted <- get "conflicts" (listOf (row "Conflict" ((,,) <$> get "todo" str <*> get "kind" str <*> get "writes" (listOf str))))
  let dag = M.fromList objects
  pure $ check (render (Int seed)) (readLog todos dag) $ \l -> concat
    [ expect "names" (map fst objects) (map (nameOf . snd) objects)
    , expect "tips" wantTips (tipsOf dag)
    , expect "linearisation" (Right wantLinear) (linear dag)
    , expect "parents" (M.fromList wantParents) (M.map parentsOf dag)
    , expect "env" env
        [(t, b) | (g, t) <- M.keys (streams l), b <- bindings (environment l (Moment later (reference ["triage"])) g) t]
    , expect "conflicts" conflicted
        [(t, kind', writes) | x@(_, t) <- M.keys (streams l), (r, writes) <- conflicts l (Moment later (reference ["triage"])) x
        , kind' <- [T.toLower (T.pack (show r))]]
    , expect "verify" (map Just verdict) (map says (verify todos (reference ["triage"]) (stored objects)))
    ]

-- | A store that holds these objects, and nothing else.
stored :: [(Name, Object)] -> Files
stored objects = M.fromList [("objects/" <> name <> ".py", Bytes (encodeUtf8 (printed object o))) | (name, o) <- objects]

-- | An object, read from its print. It prints back as the same bytes.
objectRow :: Literal -> Either Why (Name, Object)
objectRow = row "Object" $ do
  name <- get "name" str
  o <- get "literal" $ \x -> do
    source <- str x
    o <- parsed object source
    if printed object o == source then Right o else Left ("the print differs: " <> source)
  pure (name, o)

-- | An instant after every write of the vectors.
later :: Time
later = fromCivil (9999, 1, 1)
