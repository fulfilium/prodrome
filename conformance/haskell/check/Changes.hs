-- | @change.py@: what a writer adds to a store (SPEC §3).
module Changes (changes) where

import qualified Data.Map as M
import Data.Text (Text)

import Dag
import Dags
import Env
import Fold
import Form
import Literal
import Meaning
import Object
import Standing
import Store
import Term (closedOf)
import Terms (near)
import Todo
import Vector
import Verify (says, verify)

-- | A case can start from a store of @dag.py@, so the check reads both files.
changes :: Literal -> Literal -> Check
changes dagFile file = check "change.py" (do
  bases <- row "Dags" (get "dags" (listOf seeded)) dagFile
  row "Changes" (get "cases" (listOf (changeCase bases))) file) concat
  where seeded = row "DagCase" $ do
          entry <- (,) <$> get "seed" int <*> get "objects" (listOf objectRow)
          entry <$ mapM_ (`get` raw) ["tips", "linearisation", "parents", "verify", "env", "conflicts"]

data Step = Step { op, genesis_, said, answer :: Text, writes :: Bool }

changeCase :: [(Integer, [(Name, Object)])] -> Literal -> Either Why Check
changeCase bases = row "ChangeCase" $ do
  name <- get "name" str
  seed <- get "dag" (optional int)
  base <- get "base" (listOf objectRow)
  steps <- get "steps" (listOf (row "Step" (Step <$> get "op" str <*> get "genesis" str <*> get "event" str <*> get "answer" str <*> get "writes" bool)))
  wrote <- get "objects" (listOf objectRow)
  verdict <- get "verify" (listOf str)
  at <- get "at" Vector.time
  prices <- get "prices" (listOf (row "Price" ((,,,) <$> get "genesis" str <*> get "todo" str <*> get "state" str <*> get "value" raw)))
  let start = M.fromList (base ++ maybe [] (\s -> concat [os | (s', os) <- bases, s == s']) seed)
      (dag, answers) = foldl (\(d, done) step -> let (d', c) = perform d step in (d', done ++ c)) (start, []) steps
      now = Moment at (reference ["triage"])
  pure $ check name (Right ()) $ \() -> answers
    ++ expect "objects" (M.fromList wrote) (dag `M.difference` start)
    ++ expect "verify" (map Just verdict) (map says (verify todos (reference ["triage"]) (stored (M.toList dag))))
    ++ check "read" (readLog todos dag) (\l -> concat
         [ expect (t <> ": state") state (stateOf (bindings (environment l now g) t))
           ++ case value of
                None -> []
                Str _ -> near (t <> ": value") Nothing (worth l g t)
                x -> check (t <> ": value") (num x) (\v -> near t (Just v) (worth l g t))
         | (named, t, state, value) <- prices, g <- writingInto dag named
         , let worth l' g' t' = closedOf (flatten l' now (g', t')) >>= \t'' -> meaning (environment l' now g') t'' at ])

-- | The prodrome that a handle writes into. An empty name is the one prodrome
-- of the store, or the legacy one where the store has it.
writingInto :: Dag -> Text -> [Name]
writingInto dag = \case
  "" -> case [g | (g, o) <- M.toList dag, isLegacyRoot o] of
    g : _ -> [g]
    [] -> [g | (g, Genesis {}) <- M.toList dag]
  g -> [g]
  where isLegacyRoot = \case { Sealed Nothing _ -> True; _ -> False }

perform :: Dag -> Step -> (Dag, Check)
perform dag step = case writingInto dag (genesis_ step) of
  [g] -> case (op step, said step) of
    ("append", source) -> either (const (refused "a refusal")) added (parsed (events todos) source >>= \e -> append todos g e dag)
    ("snapshot", "") -> either (const (refused "a refusal")) added (snapshot g dag)
    _ -> (dag, expect "op" (op step) "append or snapshot")
  _ -> refused "a refusal: the store holds several prodromes"
  where
    refused what = (dag, expect what (answer step, writes step) ("", False))
    added (name, new) = (maybe dag (\o -> M.insert name o dag) new, expect (op step) (answer step, writes step) (name, maybe False (const True) new))

stateOf :: [Binding] -> Text
stateOf = \case { [Done _] -> "completed"; [Dropped _] -> "cancelled"; _ -> "open" }
