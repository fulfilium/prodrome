-- | Every answer that the command line gives about a store, beside the answer
-- of this program.
module Compare (Prodrome, against, Difference (..), seeds) where

import qualified Data.ByteString as B
import Control.Exception (finally)
import Data.Either (isRight, rights)
import Data.Foldable (toList)
import Data.List (nub, sort)
import qualified Data.Map as M
import Data.Maybe (fromMaybe, isJust, isNothing)
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (encodeUtf8)
import System.Directory
import System.Exit
import System.Process

import Body (limitByDefault)
import Definition (definitions)
import Env
import Event (Event (Authored, Completed, subtodos, todo))
import qualified Event
import Explain (isoText)
import Fold
import qualified Form
import Generate
import Goals hiding (reading)
import Json
import Link (Lack (..), Stores (..), functionOf, inForce, loopPath)
import qualified Link
import Literal
import Object
import Plan (Objective (tree), level)
import Standing
import qualified Store
import Term (Decay (..), Least (..), Piece (..), Piecewise (..), Ref (..), RefIn (..), Rising (..), Tree (Term), absent)
import Todo (Register (Entry), effectsOf, todos)
import Verify (Finding (..), verify)
import qualified Verify
import Vector
import View hiding (Entry)
import Words

-- | The path of the command line.
type Prodrome = FilePath

-- | The answer that differs, the two answers, and the numbers of the entries of
-- DIFFERENCES.md that explain it.
data Difference = Difference { answer :: Text, both :: Text, explained :: [Int] } deriving (Eq, Show)

-- | A seed for each entry of DIFFERENCES.md that a random store can show.
seeds :: [(Int, Int)]
seeds = [(1, 4674), (3, 50), (5, 5768), (6, 5093), (7, 2065), (9, 7179)]

-- | Write the store of a script into a new directory, ask the command line
-- about it, and remove the directory.
against :: Prodrome -> FilePath -> Script -> IO [Difference]
against prodrome directory s = do
  createDirectoryIfMissing True (directory ++ "/objects")
  (do mapM_ (\(path, bytes) -> B.writeFile (directory ++ "/" ++ T.unpack path) bytes) files
      map difference . failing . concat <$> sequence
        (if null found then [verified, listed, concat <$> mapM one (universe 0 ++ universe 1), written] else [verified, refused])
    ) `finally` removeDirectoryRecursive directory
  where
    files = damaged (damage s) [(path name, Form.printed object o) | (name, o) <- M.toList (graph s)]
    path name = "objects/" <> name <> ".py"
    -- A store that verifies has lost whole objects, and nothing that rests on one.
    dag = M.filterWithKey (\name _ -> path name `elem` map fst files) (graph s)
    difference (what, why) = Difference about (what <> " " <> why) [n | (n, answers, True) <- known, about `elem` answers]
      where about = fst (T.breakOn " of " what)
    found = verify (beside todos definitions) (policy m) (M.fromList [(path, Verify.Bytes bytes) | (path, bytes) <- files])

    ask args = do
      (code, out, err) <- readCreateProcessWithExitCode (proc prodrome (args ++ ["--store", directory] ++ (if doubted s then ["--untrusted", "bob"] else []))) { env = Just [("PRODROME_ACTOR", "ada")] } ""
      pure (case code of ExitSuccess -> 0; ExitFailure n -> n, T.pack out, T.pack err)
    dated args = ask (args ++ ["--at", T.unpack (isoText (asked s))])

    -- The findings of verify, each with its sentence.
    verified = do
      (code, out, _) <- ask ["verify"]
      let said = [l | l <- T.lines out, not ("ok: " `T.isPrefixOf` l)]
      pure (expect "verify" code (if null found then 0 else 1 :: Int)
        ++ expect "number of findings" (length said) (length found)
        ++ concat [holds ("a sentence of verify: " <> w) (any (w `T.isPrefixOf`) said) | Finding _ _ (Just w) <- found])

    m = Moment (asked s) (if doubted s then reference ["bob"] else everything)
    rows = entries limitByDefault M.empty dag m
    here = filter (exists (asked s)) rows
    l' = sideOf todos dag
    stores = storesOf limitByDefault M.empty dag l' m
    words' = namesOf (sideOf definitions dag) (policy m)

    -- The entries of DIFFERENCES.md: the answers that each one changes, and
    -- whether the store holds its case.
    known =
      [ (1, ["spec", "shown", "value", "waits", "price", "level", "rows"], any emptied rows)
      , (3, ["price", "level"], loops (asked s))
      , (5, ["conflicts"], any (any (isEntry . fst) . conflicting) rows)
      , (6, ["number", "a sentence"], all (`elem` map kind found) ["broken", "dated"])
      , (7, ["price", "level"], any loops (0 : instants))
      , (9, ["price", "level"], or [decays [] n | e <- rows, let n = node e, not (isDecay (functionOf stores n))]) ]
    -- Whether the function of a todo reads as a decay that ended: a reference
    -- stands for the function of its todo, and a function that changed stands
    -- for its piece in force where it is not clean.
    decays seen n = n `notElem` seen && case t of
        Term (Decay { endDate = ends }) -> ends <= asked s
        Term (Ref _) -> next
        Term (RefIn _ _) -> next
        _ -> False
      where
        f = functionOf stores n
        t = case f of
          Term (Piecewise h (Rising ps)) | not (clean n) -> inForce (asked s) h ps
          _ -> f
        next = or [decays (n : seen) m' | Right m' <- inForceOf stores n (asked s)]
    isDecay t = case t of Term (Decay {}) -> True; _ -> False
    -- Whether every todo that a function reaches, at any instant, is there and
    -- on no loop.
    clean n = all (\m' -> all isRight (reads' m') && stands m' && m' `notElem` closure (rights (reads' m'))) (closure [n])
    stands (g, x) = maybe False (M.member x . Link.functions) (M.lookup g (prodromes stores))
    closure ns = let more = nub (ns ++ concatMap (rights . reads') ns) in if length more == length ns then ns else closure more
    reads' n = nub (concat [inForceOf stores n t | t <- 0 : instants])
    instants = [t | o <- M.elems dag, t <- timesIn (Form.write object o)]
    timesIn = \case DateTime t -> [t]; Tuple xs -> concatMap timesIn xs; Apply _ xs -> concatMap (timesIn . snd) xs; _ -> []
    loops t = or [isJust (loopPath stores (node e) t) | e <- rows]
    emptied e = or [True | Say _ (About _ (Authored { todo = x, subtodos = _ : _ })) <- acts s, x == snd (node e)]
      && absent `elem` parts (function e)
    parts t = t : case t of
      Term (Piecewise h ps) -> concatMap parts (h : [p.term | p <- toList ps])
      Term (Least ts) -> concatMap parts ts
      _ -> []
    isEntry = \case Entry _ -> True; _ -> False
    plan = goals limitByDefault M.empty dag m
    -- The command line prices each todo against the root of the prodrome whose
    -- genesis has the least name (SPEC §7.6).
    top = case roots plan (minimum [g | n <- [0, 1], let g = nameOf (genesisOf n), M.member g (graph s)]) of [x] -> Just x; _ -> Nothing
    levelOf e = let o = objective plan (node e) in tree o (level o (asked s) M.empty (\_ _ -> 1)) (asked s)
    rowValue e = case value e of Reads v _ -> v; Unlinked _ -> Nothing
    -- The number of a row in a list: its price, or its level where it has none.
    column e = maybe (levelOf e) Just (priceIn e)
    priceIn e = top >>= \r -> priceOf 0.5 plan (asked s) r (node e)

    -- A store that does not verify gives no row.
    refused = do
      (code, _, _) <- dated ["list", "--json"]
      pure (expect "exit of list, where the store does not verify" code 4)

    listed = do
      (code, out, err) <- dated ["list", "--json"]
      let open = [e | e <- here, all (== StillOpen) (outcome e)]
      pure (expect ("exit of list: " <> err) code 0 ++ check "rows of list" (json out) (\x ->
        expect "todos of list" (sort (textsOf "order" x)) (sort (map (snd . node) open))
        ++ holds "order of list: ascending in value, ties by name, then the todos without a number" (ascends (concatMap rowsOf (textsOf "order" x)))))

    rowsOf x = [e | e <- rows, snd (node e) == x]
    -- Numbers of two functions that agree to 1e-9 can differ in the last digit of the command line, so they stand in either order.
    ascends es = and (zipWith before es (drop 1 es))
    before a b = case (rowValue a, rowValue b) of
      (Just v, Just w) | function a == function b, v == w -> node a < node b
                       | otherwise -> v <= w + 1e-9
      (Nothing, Nothing) -> node a < node b
      (v, _) -> isJust v

    one x = do
      (code, out, err) <- dated ["show", T.unpack x, "--json"]
      pure $ case [e | e <- rows, snd (node e) == x] of
        [] -> expect ("exit of show, where no event names " <> x <> ": " <> err) code 3
        e : _ -> expect ("exit of show " <> x <> ": " <> err) code 0
          ++ (case json out >>= rowOf of Left why -> expect ("row of " <> x) (Left why) (Right ()); Right r -> [o { place = place o <> " of " <> x } | o <- theRow e r])
      where rowOf answer' = case field' "entries" answer' of
              Just (Tuple [r]) -> Right (answer', r)
              _ -> Left "not one row"

    theRow e (whole, r) = concat
      [ text "todo" (Str (snd (node e)))
      , text "state" (Str (T.intercalate "|" (map (kindOf) (outcome e))))
      , text "claimed" (maybe (Str "") (Str . T.intercalate "|" . map kindOf) (claim e))
      , text "begun" (Str (isoText (begun e)))
      , text "stream" (Tuple (map Str (stream e)))
      , text "content" (case content e of [] -> None; [c] -> Str c; cs -> Tuple (map Str cs))
      , text "unconfirmed" (Bool (refusesClaim (confidence e) || unconfirmed (confidence e)))
      , text "spec" (Str (Form.printed Form.form (function e)))
      , text "shown" (Str (shown (words' (fst (node e))) (function e)))
      , expect "conflicts" (maybe 0 size (field' "conflicts" r)) (length (conflicting e))
      , case value e of
          Reads v path -> number "value" v ++ expect "loop" (isNull "loop" r) (path == Nothing) ++ expect "links" (isNull "unlinked" r) True
          Unlinked _ -> text "value" None ++ expect "links" (isNull "unlinked" r) False
      , expect "calls" [h | Just (Tuple cs) <- [field' "calls" r], c <- cs, Just (Str h) <- [field' "definition" c]] (callsOf (function e))
      , case value e of
          Unlinked _ -> []
          _ -> expect "waits" (sort (listIn "waits" r)) (sort [write' g x | (g, x) <- nub (map (either lacking id) (inForceOf stores (node e) (asked s)))])
      , expect "effects" (textsOf "effects" whole) (map (Form.printed Event.effects) (effectsOf l' m (fst' e, snd (node e))))
      , if exists (asked s) e then numbers else []
      ]
      where
        -- A list shows no row before the todo exists, and law 207 gives none a number.
        numbers = (case (field' "price" r, top) of
          (Nothing, Nothing) -> []
          (Just None, Just _) -> expect "price" Nothing (column e)
          (Just _, Just _) -> number "price" (column e)
          (has, _) -> expect "price" (show has) (show top))
          ++ if isNothing (field' "level" r) then near' "level" (rowValue e) (levelOf e) else number "level" (levelOf e)
        fst' = fst . node
        lacking = \case LacksEntity g x -> (g, x); LacksStore s' x -> (s', x)
        write' g x = Tuple [if g == fst (node e) then None else Str g, Str x]
        listIn key r' = [Tuple [fromMaybe None (field' "store" w), fromMaybe None (field' "entity" w)] | Just (Tuple ws) <- [field' key r'], w <- ws]
        text key want = expect key (fromMaybe (Str "no key") (field' key r)) want
        number key v = case field' key r of
          Just (Str "absent") -> expect key Nothing v
          Just x | Right d <- num x -> [o | o <- expect key (T.pack (show d)) (T.pack (show (shortly v))), not (close d v)]
          x -> expect key (T.pack (show x)) (T.pack (show v))
        close d = maybe False (\v -> abs (toRational d - v) <= 1e-9)
        near' key a b = [o | maybe (b /= Nothing) (\v -> not (close v b)) (shortly a), o <- expect key (shortly a) (shortly b)]
        shortly = fmap fromRational :: Maybe Rational -> Maybe Double

    -- What a completion adds, and then what a snapshot of the whole adds.
    written = case [g | n <- [0, 1], let g = nameOf (genesisOf n), M.member g dag] of
      [g] | x : _ <- [x | (_, x) <- M.keys (streams l')] -> do
        before <- objects
        (code, _, err) <- dated ["done", T.unpack x]
        after' <- objects
        let made = Store.append todos g (Completed x (asked s) "ada" "") dag
            dag' = case made of Right (name, Just o) -> M.insert name o dag; _ -> dag
        (code', _, err') <- ask ["snapshot"]
        last' <- objects
        let attested = Store.snapshot g dag'
        pure (expect ("exit of done: " <> err) code 0 ++ expect "the completion" (filter (`notElem` before) after') (added made)
          ++ expect ("exit of snapshot: " <> err') code' 0 ++ expect "the snapshot" (filter (`notElem` after') last') (added attested))
      _ -> pure []
    added = \case Right (name, Just _) -> [name]; _ -> []
    objects = sort . map (T.dropEnd 3 . T.pack) <$> listDirectory (directory ++ "/objects")

textsOf :: Text -> Literal -> [Text]
textsOf key x = [t | Just (Tuple xs) <- [field' key x], Str t <- xs]

field' :: Text -> Literal -> Maybe Literal
field' key = \case Apply _ fields -> lookup (Just key) fields; _ -> Nothing

isNull :: Text -> Literal -> Bool
isNull key = (== Just None) . field' key

size :: Literal -> Int
size = \case Apply _ xs -> length xs; Tuple xs -> length xs; _ -> 0

-- | The files of a store after each damage.
damaged :: [Damage] -> [(Text, Text)] -> [(Text, B.ByteString)]
damaged harms files = foldl harm [(path, encodeUtf8 source) | (path, source) <- files] harms
  where
    harm fs = \case
      Lost n -> zap n (const Nothing) fs
      Changed n -> zap n (Just . (<> "\n")) fs
      Torn n -> zap n (Just . B.dropEnd 1) fs
      Stray -> ("objects/stray.txt", "") : filter ((/= "objects/stray.txt") . fst) fs
    zap _ _ [] = []
    zap n f fs = case splitAt (n `mod` length fs) fs of
      (before, (path, bytes) : after') -> before ++ [(path, bytes') | Just bytes' <- [f bytes]] ++ after'
      (before, []) -> before
