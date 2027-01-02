{-# LANGUAGE NoFieldSelectors #-}
-- | @folds.py@ (SPEC §6.1 to §6.5), and the readings of the costs and of
-- the entries: @costs.py@ and @entries.py@.
module Folds (folds, answers, group, chain, sealed) where

import Data.List (mapAccumL, sort)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Dag (Dag)
import Env
import Event
import Flow
import Fold
import Form
import Hex
import Literal
import Object
import Standing
import Term (Term, absent)
import Todo hiding (Spec)
import Union
import Vector

-- | The log of a chain of legacy objects, each on the one before.
chain :: [Literal] -> Either Why Todos
chain = sealed &. M.fromList &. readLog todos

-- | A legacy chain, with one object for each event.
sealed :: [Literal] -> [(Name, Object)]
sealed = mapAccumL link Nothing &. snd
  where
    link before e = (Just (nameOf o), (nameOf o, o)) where o = Is (Sealed (Previous before) e) :: Object

newtype Folds = Folds { logs :: [FoldCase] } deriving (Generic) deriving anyclass (Written)

data FoldCase = FoldCase
  { seed :: Count
  , untrusted :: [Text]
  , events :: [Print Literal]
  , at :: Time
  , env :: [State]
  , specs :: [Spec]
  , content :: [Content]
  , flatten :: [Spec]
  , historyAt :: [State]
  } deriving (Generic, Written)

data Spec = Spec { todo :: Text, term :: Print Term } deriving (Eq, Show, Generic, Written)
data Content = Content' { todo :: Text, event :: Print Event } deriving (Eq, Show, Generic, Written)

folds :: Literal -> Check
folds = rows @Folds "folds.py" \file -> concatMap foldCase file.logs

foldCase :: FoldCase -> Check
foldCase c = check (printed form c.seed) (chain [e | Print e <- c.events]) \l ->
  let moment = Moment c.at (reference c.untrusted)
      each :: (Text -> Print a -> row) -> (Entity -> [a]) -> [row]
      each row f = [row x (Print a) | (g, x) <- M.keys l.streams, a <- f (g, x)]
      found = [(x, b) | (g, x) <- M.keys l.streams, b <- (environment l moment g).bindings x]
  in concat
    [ expect "env" (map stands c.env) found
    , expect "specs" c.specs (each Spec (specs l moment))
    , expect "content" c.content (each Content' \x -> candidates l moment x Content)
    , expect "flatten" c.flatten (each Spec \x -> filter (/= absent) [flatten l moment x])
    , expect "history" (map stands c.historyAt) found
    ]

-- * The costs and the entries

-- | A file of prints, and of folds over changes that name their deps by
-- position. The two files have one shape, under two names.
data Answers
  = CostsVectors { prints :: [Given], folds :: [Asked] }
  | EntryVectors { prints :: [Given], folds :: [Asked] }
  deriving (Generic, Written)

-- | A print, with its canonical print or a word of its refusal.
data Given
  = CostPrint { why :: Text, text :: Text, canonical, says :: Maybe Text }
  | EntryPrint { why :: Text, text :: Text, canonical, says :: Maybe Text }
  deriving (Generic, Written)

-- | A fold, with the sorted prints of its candidates.
data Asked
  = CostFold { why :: Text, events :: [Placed], at :: Time, candidates :: [Text] }
  | EntryFold { why :: Text, events :: [Placed], at :: Time, candidates :: [Text] }
  deriving (Generic, Written)

data Placed
  = CostWrite { event :: Print Literal, deps :: [Count] }
  | EntryWrite { event :: Print Literal, deps :: [Count] }
  deriving (Generic, Written)

answers :: Text -> Literal -> Check
answers name = rows @Answers name \file ->
  concatMap oneGiven file.prints ++ concatMap (asked (answerOf file)) file.folds
  where
    answerOf = \case
      CostsVectors {} -> \l m x -> map cost (M.toList (costsOf l m x)) ++ map seen (seenOf l m x)
      EntryVectors {} -> \l m x -> map entry (entriesOf l m x)
    cost (goal, left) = T.concat ["Cost(goal=", printed form goal, ", left=", printed form left, ")"]
    seen (spec, over) = T.concat ["Seen(spec=", printed form spec, ", over=", printed form over, ")"]
    entry e = T.concat
      ["Entry(id=", printed form e.entry, ", kind=", printed form e.kind, ", words=", printed form e.words, ")"]

oneGiven :: Given -> Check
oneGiven c = case (parsed event c.text, c.says) of
  (Left refusal, Just part) -> holds (T.concat [c.why, ": ", refusal, " names ", part]) (part `T.isInfixOf` refusal)
  (Right e, Just part) -> holds (T.concat [c.why, ": ", printed event e, " is refused with ", part]) False
  (Right e, Nothing) -> expect c.why c.canonical (Just (printed event e))
  (Left _, Nothing) -> expect c.why c.canonical Nothing

asked :: (Todos -> Moment -> Entity -> [Text]) -> Asked -> Check
asked answer c = check c.why (readLog todos dag) \l ->
  expect "candidates" c.candidates (sort (answer l (Moment c.at everything) (root, "alpha")))
  where (root, dag) = group [(e, w.deps) | w <- c.events, let Print e = w.event]

-- | One prodrome of changes, each naming its deps by their positions.
group :: [(Literal, [Count])] -> (Name, Dag)
group writes = (root, M.fromList ((root, genesis) : named))
  where
    genesis = Is (Genesis "" (Hex (T.replicate 32 "0")))
    root = nameOf genesis
    named = [(nameOf c, c) | (e, deps) <- writes, let c = Is (Change root (Names (distinct (map place deps))) e)]
    place dep = fst (named !! fromIntegral dep)
