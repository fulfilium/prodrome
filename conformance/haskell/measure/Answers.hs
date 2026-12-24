-- | The three questions that the measurement asks of a store, answered with the
-- functions of @src/@. The native program and the WebAssembly modules call this
-- module, so the two builds run the same code.
--
-- A store is given as the prints of its objects, one print on each line. An
-- answer is one line for each todo or for each knot.
module Answers (Question (..), answer, held, row) where

import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Body (limitByDefault)
import Dag (history)
import Env (nothingBound)
import Fold
import Form (instant, parsed)
import Hex
import Link
import Literal
import Meaning (Value, meaning)
import Object (Object, Name, object)
import Series (series)
import Standing (everything)
import Chain (normalize)
import Term (hashOf)
import Todo (flatten, todos)
import View (Entry (node, value), Reading (..), entries, inListOrder, storesOf)

data Question = List | Hashes | SeriesOf Text

-- | The answer to a question at an instant, which is written as a literal.
answer :: Question -> Text -> Text -> Either Why Text
answer question at store = do
  now <- parsed instant at
  objects <- held store
  let dag = history objects
      written = sideOf todos dag
      moment = Moment now everything
  case question of
    List -> Right (T.unlines [row (node e) (value e) | e <- inListOrder (entries limitByDefault M.empty dag moment)])
    Hashes -> Right (T.unlines [line (snd x) (digits (hashOf (flatten written moment x))) | x <- M.keys (streams written)])
    SeriesOf todo -> do
      (from, to) <- (,) <$> parsed instant "datetime(2026, 9, 1, 0, 0)" <*> parsed instant "datetime(2026, 10, 1, 0, 0)"
      let stores = storesOf limitByDefault M.empty dag written moment
      home <- case [g | (g, p) <- M.toList (prodromes stores), M.member todo (functions p)] of
        g : _ -> Right g
        [] -> Left (T.append "no todo " todo)
      Right (T.unlines [line (T.pack (show t)) (number v) | (t, v) <- over (link stores (home, todo)) from to])

-- | The objects whose prints are the lines of a text, by their names.
held :: Text -> Either Why (M.Map Name Object)
held = fmap M.fromList . traverse read1 . filter (not . T.null) . T.lines
  where read1 source = (,) (sha256 source) <$> parsed object source

-- | The line of a todo in the answer to 'List'.
row :: Node -> Reading -> Text
row x = line (snd x) . \case
  Reads v _ -> number v
  Unlinked _ -> "none"

line :: Text -> Text -> Text
line a b = T.unwords [a, b]

number :: Value -> Text
number = maybe "none" (T.pack . show . (fromRational :: Rational -> Double))

-- | The series of a linked term over a window: the series of the normal form of
-- the closed term of each stretch of the window, with no state bound. A stretch
-- ends one second before the next one begins.
over :: Linked -> Time -> Time -> [(Time, Value)]
over linked from to = concat (zipWith part linked (map (Just . fst) (drop 1 linked) ++ [Nothing]))
  where
    part (lo, standing) next
      | start > to || maybe False (<= start) after = []
      | otherwise = case standing of
          Closed u -> let drawn = normalize u in series (meaning nothingBound drawn) drawn start end
          OnLoop -> [(start, Nothing), (end, Nothing)]
          Unknown _ -> []
      where
        start = maybe from (max from) lo
        after = next >>= id
        end = maybe to (\n -> if n <= to then max start (n - second) else to) after
