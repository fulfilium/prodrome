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
import Fold
import Goals (Goals (..), Group (..), targets)
import Term (Term)
import Todo

-- | Entries, each with the ancestor that carries it and its distance.
type Context = [(Int, Text, EntryRevised Term)]

-- | The entries of each generation, nearest first. A todo stands in the first
-- generation that reaches it.
context :: Todos -> Moment -> Goals -> Entity -> Context
context l m gs (g, x) = concat (zipWith level [0 ..] (generations S.empty [x]))
  where
    level n xs = [(n, y, e) | y <- xs, e <- entriesOf l m (g, y)]
    generations seen xs = case filter (`S.notMember` seen) xs of
      [] -> []
      new -> new : generations (S.union seen (S.fromList new)) (S.toAscList (S.fromList (concatMap parents new)))
    parents y = sort ([z | ((g', z), Group ms _) <- M.toList (groups gs), g' == g, (_, _, n) <- ms, n == (g, y)]
      ++ concatMap targets (effectsOf l m (g, y)))

-- | The longest prefix whose words hold at most some bytes.
cut :: Int -> Context -> Context
cut budget entries' = map fst (takeWhile ((<= budget) . snd) (zip entries' (drop 1 (scanl (+) 0 (map size entries')))))
  where size (_, _, e) = B.length (encodeUtf8 (coerce e.words))
