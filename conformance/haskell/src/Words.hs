-- | SPEC §6, item 7, "The words of a row": a function as a reader sees it, with
-- each call by the name of its body.
module Words (Head (..), headOf, namesOf, shown, callsOf) where

import Data.List (nub)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T

import Definition
import Explain (isoText)
import Fold
import Form (write)
import Literal
import Object (Name)
import Standing
import Term

-- | The word for a body: a name that reads it alone, a name that reads it
-- among others, or none.
data Head = Named Text | Contested Text | Nameless deriving (Eq, Show)

headOf :: [(Text, [Name])] -> Name -> Head
headOf names h = case ([w | (w, [h']) <- names, h' == h], [w | (w, hs) <- names, h `elem` hs]) of
  (w : _, _) -> Named w
  (_, w : _) -> Contested w
  _ -> Nameless

-- | Each word of a prodrome, in the order of its bytes, with the bodies that it
-- reads.
namesOf :: Log Defined () -> Policy -> Name -> [(Text, [Name])]
namesOf l who g = [(w, map bodyHash (bodiesIn l who (g', w))) | (g', w) <- M.keys (streams l), g' == g]

-- | A term with each call by its word. A term without a call is its canonical
-- print, and an argument of a call has a shorter form where it has one.
shown :: [(Text, [Name])] -> Term -> Text
shown names = renderWith asCall . write term
  where
    asCall = \case
      Apply "Call" [(_, Str h), (_, Tuple args)] -> Just (T.concat [wordOf h, "(", T.intercalate ", " (map argument args), ")"])
      _ -> Nothing
    wordOf h = case headOf names h of
      Named w -> w
      Contested w -> w <> "?"
      Nameless -> "#" <> T.take 8 h
    argument = \case
      DateTime t -> isoText t
      TimeDelta s | s `mod` day == 0 -> render (Int (s `div` day)) <> "d"
                  | s `mod` hour == 0 -> render (Int (s `div` hour)) <> "h"
      Str x -> x
      Apply "Flat" [(_, x)] -> render x
      Apply "Ref" [(_, Str x)] -> if isNumber' x then "todo:" <> x else x
      Apply "RefIn" [(_, Str store), (_, Str x)] -> store <> "/" <> x
      x -> renderWith asCall x
    isNumber' x = case parse x of Right (Int _) -> True; Right (Float _) -> True; _ -> False

-- | The bodies that a term calls, in the order of the first call of each.
callsOf :: Term -> [Name]
callsOf t = nub (go (write term t))
  where
    go = \case
      Apply "Call" [(_, Str h), (_, args)] -> h : go args
      Apply _ args -> concatMap (go . snd) args
      Tuple xs -> concatMap go xs
      _ -> []
