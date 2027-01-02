-- | Every answer that the command line gives about a store, beside the answer
-- of this program.
module Compare (against, Difference (..)) where

import Control.Exception (evaluate, finally)
import Control.Monad (forM_)
import qualified Data.ByteString as B
import Data.List (nub, sort, (\\))
import qualified Data.Map as M
import Data.Maybe (fromMaybe, isJust, isNothing)
import Data.Text (Text)
import qualified Data.Text as T
import System.Directory
import System.FilePath ((</>))

import Case
import Command
import Env
import Event (Completed (..), about)
import Explain (isoText)
import Flow
import qualified Form
import Fold (Moment (..), streams)
import Hex
import Json
import Known (known)
import Link (Home, Lack (..))
import Literal
import Goals (objective)
import Meaning (Value)
import Script
import Store
import Plan (Moved (..), moved)
import Todo (costsOf, todos)
import Vector
import Verify (Finding (..))
import View
import Words

-- | The answer that differs, the two answers, and the numbers of the entries of
-- DIFFERENCES.md that explain it.
data Difference = Difference { answer :: Text, both :: Text, explained :: [Int] } deriving (Eq, Show)

-- | Write the store of a script into a new directory, ask the command line
-- about it, and remove the directory. The length needs every comparison, so no
-- comparison keeps its store after this.
against :: Prodrome -> FilePath -> Script -> IO [Difference]
against prodrome directory s = do
  createDirectoryIfMissing True (directory </> "objects")
  found <- (write >> differences) `finally` removeDirectoryRecursive directory
  found <$ evaluate (length found)
  where
    c = caseOf s
    write = forM_ c.held \(path, bytes) -> B.writeFile (directory </> T.unpack path) bytes
    differences = sequence questions &> concat &. failing &. map (difference c)
    questions
      | null c.found =
          [verified c ask, listed c dated]
            ++ map (one c dated) (universe 0 ++ universe 1)
            ++ [written c directory ask dated]
      | otherwise = [verified c ask, refused dated]
    ask = asking prodrome directory s.doubted
    dated args = ask (args ++ ["--at", T.unpack (isoText s.asked)])

difference :: Case -> (Text, Text) -> Difference
difference c (what, why) = Difference answer (what <> " " <> why) [n | (n, answers) <- known c, answer `elem` answers]
  where answer = fst (T.breakOn " of " what)

-- * verify

-- | The findings of verify, each with its sentence.
verified :: Case -> Ask -> IO Check
verified c ask = ask ["verify"] &> \a ->
  let said = filter (not . T.isPrefixOf "ok: ") (T.lines a.out)
  in expect "verify" a.code (if null c.found then 0 else 1)
       ++ expect "number of findings" (length said) (length c.found)
       ++ concat [ holds ("a sentence of verify: " <> sentence) (any (T.isPrefixOf sentence) said)
                 | Finding { says = Just sentence } <- c.found ]

-- | A store that does not verify gives no row.
refused :: Ask -> IO Check
refused dated = dated ["list", "--json"] &> \a ->
  expect "exit of list, where the store does not verify" a.code 4

-- * list

listed :: Case -> Ask -> IO Check
listed c dated = dated ["list", "--json"] &> \a ->
  expect ("exit of list: " <> a.err) a.code 0
    ++ check "rows of list" (json a.out) \x ->
         let order = textsOf "order" x
         in expect "todos of list" (sort order) (sort (map (node &. snd) open))
              ++ holds ascending (ascends (concatMap (rowsOf c) order))
  where
    open = [e | e <- c.rows, exists c.moment.time e, all (== StillOpen) (outcome e)]
    ascending = "order of list: ascending in value, ties by name, then the todos without a number"

-- | Whether rows stand in the order of a list. Numbers of two functions that
-- agree to 1e-9 can differ in the last digit of the command line, so they stand
-- in either order.
ascends :: [Entry] -> Bool
ascends es = and (zipWith before es (drop 1 es))
  where
    before a b = case (rowValue a, rowValue b) of
      (Just v, Just w) | function a == function b, v == w -> node a < node b
                       | otherwise -> v <= w + 1e-9
      (Nothing, Nothing) -> node a < node b
      (v, _) -> isJust v

rowValue :: Entry -> Value
rowValue e = case value e of
  Reads v _ -> v
  Unlinked _ -> Nothing

-- * show

one :: Case -> Ask -> Text -> IO Check
one c dated x = dated ["show", T.unpack x, "--json"] &> \a -> case rowsOf c x of
  [] -> expect ("exit of show, where no event names " <> x <> ": " <> a.err) a.code 3
  e : _ -> expect ("exit of show " <> x <> ": " <> a.err) a.code 0
    ++ case json a.out >>= rowIn of
         Left why -> expect ("row of " <> x) (Left why) (Right ())
         Right (whole, row) -> [o { place = o.place <> " of " <> x } | o <- theRow c e whole row]
  where
    rowIn whole = case at "entries" whole of
      Just (Tuple [row]) -> Right (whole, row)
      _ -> Left "not one row"

-- | Each field of a row, beside the field of the entry.
theRow :: Case -> Entry -> Literal -> Literal -> Check
theRow c e whole row = concat
  [ text "todo" (Str x)
  , text "state" (Str (kinds (outcome e)))
  , text "claimed" (Str (maybe "" claimedAs (claim e)))
  , text "begun" (Str (isoText (begun e)))
  , text "stream" (Tuple (name <$> stream e))
  , text "content" case content e of
      [] -> None
      [record] -> name record
      records -> Tuple (name <$> records)
  , text "unconfirmed" (Bool (refusesClaim (confidence e) || unconfirmed (confidence e)))
  , text "spec" (Str (Form.printed Form.form (function e)))
  , text "shown" (Str (foldMap (\g -> shown (namesOf c.words' c.moment.policy g) (function e)) home))
  , expect "conflicts" (maybe 0 size (at "conflicts" row)) (length (conflicting e))
  , case value e of
      Reads v path -> concat
        [ number "value" row v
        , expect "loop" (isNull "loop" row) (isNothing path)
        , expect "links" (isNull "unlinked" row) True
        , expect "waits" (sort waits) (sort [store g x' | (g, x') <- reads']) ]
      Unlinked _ -> text "value" None ++ expect "links" (isNull "unlinked" row) False
  , expect "calls" [h | call <- partsOf "calls" row, Just (Str h) <- [at "definition" call]] (digits <$> callsOf (function e))
  , holdsDown (fromMaybe None (at "holds_down" whole))
  , if exists now e then numbers c e row else []
  ]
  where
    (home, x) = node e
    now = c.moment.time
    text key want = expect key (fromMaybe (Str "no key") (at key row)) want
    name = digits &. Str
    kinds = map kindOf &. T.intercalate "|"
    waits = [(fromMaybe None (at "store" w), fromMaybe None (at "entity" w)) | w <- partsOf "waits" row]
    reads' = nub (either lacking (\(g, x') -> (label g, x')) <$> inForceOf c.stores (node e) now)
    lacking = \case
      LacksEntity g x' -> (label g, x')
      LacksStore g x' -> (g, x')
    -- Each goal that the todo holds down, with the levels of the goal.
    holdsDown told = expect "holds_down" (sort (keysOf told)) (M.keys moves) ++ concat
      [ told' "now" m.now' ++ told' "done" m.done' ++ (if has then told' "missed" m.missed else near "missed" Nothing m.missed)
      | (goal, m) <- M.toList moves, Just levels <- [at goal told]
      , let has = isJust (at "missed" levels)
            told' key = if isNull key levels then near key Nothing else number key levels ]
    moves = M.fromList
      [ (goal, m)
      | Just g <- [home], goal <- M.keys (costsOf c.writes c.moment (g, x))
      , Just m <- [moved (objective c.plan (node e)) now (node e) (home, goal)] ]
    store g x' = (if g == label home then None else Str g, Str x')

label :: Home -> Text
label = foldMap digits

-- | The price and the level of a row. A list shows no row before the todo
-- exists, and law 207 gives none a number.
numbers :: Case -> Entry -> Literal -> Check
numbers c e row = price ++ level
  where
    price = case (at "price" row, c.top) of
      (Nothing, Nothing) -> []
      (Just None, Just _) -> expect "price" Nothing (column c e)
      (Just _, Just _) -> number "price" row (column c e)
      (has, _) -> expect "price" (show has) (show c.top)
    level
      | isJust (at "level" row) = number "level" row (levelOf c e)
      | otherwise = near "level" (fromRational <$> rowValue e) (levelOf c e)

number :: Text -> Literal -> Value -> Check
number key row v = case at key row of
  Just (Str "absent") -> expect key Nothing v
  Just x | Right d <- Form.readAt Form.form "" x -> near key (Just d) v
  x -> expect key (T.pack (show x)) (T.pack (show v))

-- * done and snapshot

-- | What a completion adds, and then what a snapshot of the whole adds.
written :: Case -> FilePath -> Ask -> Ask -> IO Check
written c directory ask dated = case (geneses c.dag, map snd (M.keys c.writes.streams)) of
  ([g], x : _) -> do
    (done, made) <- adds (dated ["done", T.unpack x])
    (attested, snap) <- adds (ask ["snapshot"])
    let completed = write (append todos g (about x c.moment.time "ada" Completed)) c.dag
        whole = write (snapshot g) completed
    pure $ concat
      [ expect ("exit of done: " <> done.err) done.code 0
      , expect "the completion" made (new c.dag completed)
      , expect ("exit of snapshot: " <> attested.err) attested.code 0
      , expect "the snapshot" snap (new completed whole) ]
  _ -> pure []
  where
    write what dag = either (const dag) id (wrote dag what)
    new old dag = map digits (M.keys dag \\ M.keys old)
    adds run = do
      before <- objectsIn directory
      a <- run
      after <- objectsIn directory
      pure (a, after \\ before)

-- * The fields of an answer

at :: Text -> Literal -> Maybe Literal
at key = \case
  Apply _ fields -> lookup (Just key) fields
  _ -> Nothing

keysOf :: Literal -> [Text]
keysOf = \case
  Apply _ fields -> [key | (Just key, _) <- fields]
  _ -> []

partsOf :: Text -> Literal -> [Literal]
partsOf key x = [part | Just (Tuple xs) <- [at key x], part <- xs]

textsOf :: Text -> Literal -> [Text]
textsOf key x = [t | Str t <- partsOf key x]

isNull :: Text -> Literal -> Bool
isNull key = at key &. (== Just None)

size :: Literal -> Int
size = \case
  Apply _ xs -> length xs
  Tuple xs -> length xs
  _ -> 0
