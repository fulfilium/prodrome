-- | @link.py@, @loops.py@, @snapshot.py@ and @define.py@ (SPEC §7.2, §7.3 and
-- §7.5): references between todos, and calls of definitions.
module Links (linkFile, loopsFile, snapshotFile, defineFile) where

import Control.Monad (foldM)
import Data.List (sort)
import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import Data.Text (Text)
import qualified Data.Text as T

import Body
import Dag
import Definition (Defined, bodiesIn, bodyHash, definitions)
import Env (nothingBound)
import Event (Event, SpecRevised (..), about)
import Fold
import Folds hiding (chain)
import Form (Form (..), parsed, printed)
import Link
import Literal
import Meaning
import Object
import Standing
import Store hiding (snapshot)
import Term (Kernel, asTerm, term)
import Terms (envRow, near, sampleRow)
import Todo (todos)
import Vector
import View

linkFile :: Literal -> Check
linkFile = \file -> check "link.py" (row "Links" ((,,) <$> get "specs" (listOf (row "Spec" ((,) <$> get "todo" str <*> get "term" (as term))))
    <*> get "env" (listOf boundRow) <*> get "cases" (listOf caseRow)) file) $ \(specs, env', cases) ->
  let stores = Stores (M.singleton "" (prodrome limitByDefault M.empty (envRow env') (M.fromList specs))) M.empty
   in concat [linked stores (envRow env') c | c <- cases]
  where
    caseRow = row "LinkCase" ((,,,) <$> get "term" (as term) <*> get "standings" (listOf stretch) <*> get "samples" (listOf sampleRow)
      <*> get "path" (optional (row "LoopPath" ((,,) <$> get "todo" str <*> get "at" Vector.time <*> get "steps" (listOf stepRow)))))
    stretch = row "Stretch" ((,,,) <$> get "at" (optional Vector.time) <*> get "standing" str <*> get "linked" (optional (as (term @Kernel))) <*> get "unknown" (listOf str))
    linked stores env' (t, standings, samples', path) =
      let found = linkTerm stores "" (expand M.empty limitByDefault t)
          place = T.take 60 (printed term t)
          shown (lo, s) = case s of
            Closed u -> (lo, "term", Just u, [])
            OnLoop -> (lo, "loop", Nothing, [])
            Unknown why -> (lo, "unknown", Nothing, map snd (nodes why))
       in expect place standings (map shown found)
          ++ concat [ case standingAt found at of { Closed u -> near place want (meaning env' u at); _ -> near place want Nothing } | (at, want) <- samples']
          ++ concat [expect (place <> ": path") (Just steps') (map (stepShown "") <$> loopPath stores ("", x) at) | Just (x, at, steps') <- [path]]

stepRow :: Literal -> Either Why (Text, Text)
stepRow = row "LoopStep" ((,) <$> get "to" str <*> get "read" str)

stepShown :: Name -> Step -> (Text, Text)
stepShown home (Step y r) = (nodeName home y, case r of SameInstant -> "same-instant"; Moved -> "moved")

loopsFile :: Literal -> Check
loopsFile file = check "loops.py" (row "Loops" (get "cases" (listOf loopCase)) file) concat

loopCase :: Literal -> Either Why Check
loopCase = row "LoopCase" $ do
  name <- get "name" str
  stores <- get "stores" (listOf (row "LoopStore" ((,,,) <$> get "label" str <*> get "genesis" (optional str) <*> get "name" (optional str)
    <*> get "events" (listOf (row "LoopEvent" ((,) <$> get "event" (as raw') <*> get "parent" (optional int)))))))
  readings <- get "readings" (listOf (row "LoopReading" ((,,,) <$> get "at" Vector.time <*> get "untrusted" (listOf str) <*> get "readers" (listOf str)
    <*> get "rows" (listOf (row "LoopRow" ((,,,,) <$> get "store" str <*> get "todo" str <*> get "value" valueRow <*> get "unlinked" (listOf str) <*> get "path" (optional (listOf stepRow))))))))
  let member (label, genesis', called', events') = (label, (maybe "" id genesis', called', M.fromList (objectsOf events')))
      held = M.fromList (map member stores)
  pure $ concat
    [ check (T.take 40 name) (traverse logged readers) $ \logs ->
        let m = Moment at (reference untrusted)
            all' = Stores (M.fromList [(g, p) | (g, _, l) <- logs, p <- M.elems (prodromes (rename g (storesOf limitByDefault M.empty M.empty l m)))])
                          (M.fromList [(n, g) | (g, Just n, _) <- logs])
         in concat [ let (g, _, _) = held M.! label
                         got = case valueAt all' (g, x) at of
                           Reads v path -> (maybe (Right Nothing) (Right . Just) v, [], fmap (map (stepShown g)) path)
                           Unlinked why -> (Left (), map (nodeName g) (nodes why), Nothing)
                         place = T.concat [T.take 40 name, " ", x, " at ", render (DateTime at)]
                      in case (value', got) of
                           (Right want, (Right v, no, p)) -> near place want v ++ expect place (missing, path') (no, p)
                           (want, (v, no, p)) -> expect place (either (const True) (const False) want, missing, path') (either (const True) (const False) v, no, p)
                   | (label, x, value', missing, path') <- rows ]
    | (at, untrusted, readers, rows) <- readings, let logged r = let (g, n, dag) = held M.! r in (,,) g n <$> readLog todos dag ]
  where
    raw' = Form id (const Right)
    valueRow = \case Str "absent" -> Right (Right Nothing); None -> Right (Left ()); x -> Right . Just <$> num x
    objectsOf events' = out where out = [(nameOf o, o) | (e, parent) <- events', let o = Sealed (fst . (out !!) . fromInteger <$> parent) e]
    rename g s = s { prodromes = M.mapKeys (const g) (prodromes s) }

-- | A program event of a store that holds todos and definitions.
data Wrote = Todo Event | Definition Defined

wroteRow :: Literal -> Either Why (Integer, Wrote)
wroteRow = row "Wrote" ((,) <$> get "writer" int <*> get "event" (\x -> either (const (Definition <$> as (events definitions) x)) (Right . Todo) (as (events todos) x)))

write' :: Name -> Dag -> Wrote -> Either Why Dag
write' g dag w = do
  (name, new) <- case w of
    Todo e -> append todos g e dag
    Definition d -> append definitions g d dag
  pure (maybe dag (\o -> M.insert name o dag) new)

-- | The stores of some writers, each with its own appends to one genesis.
replicas :: [(Integer, Wrote)] -> Either Why Dag
replicas wrote = M.unions <$> sequence [foldM (write' (nameOf root)) alone [w | (i', w) <- wrote, i' == i] | i <- map fst wrote]
  where alone = M.singleton (nameOf root) root

root :: Object
root = Genesis "a store" "00000000000000000000000000000000"

type Priced = (Text, Time, Maybe Double, Maybe Text)

pricedRow :: Literal -> Either Why Priced
pricedRow = row "Priced" ((,,,) <$> get "todo" str <*> get "at" Vector.time <*> get "value" (optional num) <*> get "finding" (optional str))

priced :: Policy -> Dag -> Priced -> Check
priced who dag (x, at, want, finding) =
  case [e | e <- entries limitByDefault M.empty dag (Moment at who), snd (node e) == x] of
    [e] -> case value e of
      Reads v _ -> near place want v ++ expect place finding Nothing
      Unlinked why -> expect place (want, finding) (Nothing, says <$> listToMaybe (calls why))
    rows -> expect place 1 (length rows)
  where place = x <> " at " <> render (DateTime at)

defineFile :: Literal -> Check
defineFile = \file -> check "define.py" (row "Defines" (do
  untrusted <- get "untrusted" (listOf str)
  cases <- get "cases" (listOf (row "DefineCase" ((,,,) <$> get "why" str <*> get "events" (listOf wroteRow) <*> get "reads" (listOf pricedRow)
    <*> get "names" (listOf (row "Named" ((,,) <$> get "name" str <*> get "confirmed" (listOf str) <*> get "claimed" (listOf str)))))))
  unread <- get "unread" (listOf (row "Unread" ((,) <$> get "why" str <*> get "event" str)))
  pure (concatMap (one (reference untrusted)) cases
    ++ concat [holds (T.take 60 why) (either (const True) (const False) (parsed (events definitions) e)) | (why, e) <- unread])) file) id
  where
    one who (why, wrote, reads'', names') = check (T.take 60 why) (replicas wrote) $ \dag ->
      let defined = sideOf definitions dag
          under p x = sort (map bodyHash (bodiesIn defined p (nameOf root, x)))
       in concatMap (priced who dag) reads''
          ++ expect "the names" names' [(x, under who x, under everything x) | (_, x) <- M.keys (streams defined)]

snapshotFile :: Literal -> Check
snapshotFile file = check "snapshot.py" (row "Snapshots" (get "cases" (listOf snapshotCase)) file) concat

snapshotCase :: Literal -> Either Why Check
snapshotCase = row "SnapshotCase" $ do
  why <- get "why" str
  wrote <- get "events" (listOf wroteRow)
  source <- get "source" str
  at <- get "at" Vector.time
  t <- get "term" (as (term @Kernel))
  given <- get "samples" (listOf sampleRow)
  written <- get "written" str
  later <- get "later" (listOf wroteRow)
  reads'' <- get "reads" (listOf pricedRow)
  let place = T.take 60 why
      storeOf writer = replicas [w | w@(i, _) <- wrote, i == writer]
  pure $ check place ((,) <$> storeOf 0 <*> storeOf 1) $ \(claims, items) ->
    check place (either (Left . T.pack . show) Right (Link.snapshot (stores claims at) (nameOf root, source))) $ \snap ->
      expect place (printed term t) (printed term (taken snap))
        ++ concat [near place want (meaning nothingBound (taken snap) s) | (s, want) <- given]
        ++ check place (write' (nameOf root) items (Todo (about written at "ada" (SpecRevised (asTerm (taken snap))))) >>= \held -> foldM (write' (nameOf root)) held [w | (1, w) <- later]) (\held ->
             concatMap (priced everything held) reads'')
  where
    stores dag at = storesOf limitByDefault M.empty dag (sideOf todos dag) (Moment at everything)
