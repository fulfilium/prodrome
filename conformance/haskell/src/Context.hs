-- | SPEC §6.3, "The context of a todo": the entries that a person who works on a
-- todo reads, from the todo up to the goals that it serves.
module Context (Context, context, cut) where

import qualified Data.ByteString as B
import Data.Coerce (coerce)
import Data.List (sort)
import qualified Data.Map as M
import qualified Data.Set as S
import Data.Text (Text)
import Data.Text.Encoding (encodeUtf8)

import Event
import Flow
import Fold
import Goals (Goals (..), Group (..), targets)
import Term (Term)
import Todo

-- | Entries, each with the ancestor that carries it and its distance.
type Context = [(Int, Text, EntryRevised Term)]

-- | The entries of each generation, nearest first. A todo stands in the first
-- generation that reaches it.
context :: Todos -> Moment -> Goals -> Entity -> Context
context l m gs (g, x) = generations S.empty [x] & zipWith level [0 ..] & concat
  where
    level n xs = [(n, y, e) | y <- xs, e <- entriesOf l m (g, y)]
    generations seen xs = case filter (`S.notMember` seen) xs of
      [] -> []
      new -> new : generations (seen <> S.fromList new) (new & concatMap parents & distinct)
    parents y = sort ([z | ((g', z), Group ms _) <- M.toList (groups gs), g' == g, (_, _, n) <- ms, n == (g, y)]
      ++ concatMap targets (effectsOf l m (g, y)))

-- | The longest prefix whose words hold at most some bytes.
cut :: Int -> Context -> Context
cut budget entries' = zip entries' totals & takeWhile (snd &. (<= budget)) &> fst
  where totals = entries' &> size & scanl (+) 0 & drop 1
        size (_, _, e) = B.length (encodeUtf8 (coerce e.words))
