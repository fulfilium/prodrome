{-# LANGUAGE NoFieldSelectors #-}
-- | @view/*.py@ and @absent/view.py@ (SPEC §6, item 7): the entry of each todo.
module Views (views) where

import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Body (limitByDefault)
import Env
import Explain (isoText)
import Flow
import Fold (Moment (..))
import Folds (sealed)
import Form
import Literal
import Object (Name)
import Standing
import Term (Term)
import Vector
import View

data Views = View { _policy :: Text, untrusted :: [Text], cases :: [ViewCase] } deriving (Generic, Written)

data ViewCase = ViewCase { seed :: Count, events :: [Print Literal], instants :: [Asked] }
  deriving (Generic, Written)

data Asked = Asked { at :: Time, entries :: [Row] } deriving (Generic, Written)

data Row = Row
  { todo :: Text
  , state :: Text
  , at :: Text
  , claimed :: Text
  , value :: Maybe Worth         -- ^ none where the value waits on a store
  , unconfirmed :: Bool
  , conflicts :: [Literal]
  , content :: Maybe Name
  , spec :: Print Term
  , stream :: [Name]
  } deriving (Generic, Written)

views :: Literal -> Check
views = rows @Views "a view" \file -> concatMap (viewCase (reference file.untrusted)) file.cases

viewCase :: Policy -> ViewCase -> Check
viewCase policy c = c.instants & concatMap \asked ->
  let name = T.concat [seed, " at ", render (DateTime asked.at)]
      got = entries limitByDefault M.empty dag (Moment asked.at policy)
  in expect (at name) (map (.todo) asked.entries) (map ((.node) &. snd) got)
    ++ concat (zipWith (agrees (at name)) asked.entries got)
  where
    seed = printed form c.seed
    at name = seed <> ": " <> name
    dag = M.fromList (sealed [e | Print e <- c.events])

agrees :: Text -> Row -> Entry -> Check
agrees name row e = concat
  [ expect (at "state") [(row.state, row.at)] [(kindOf b, since b) | b <- e.outcome]
  , expect (at "claimed") [row.claimed] (maybe [""] (map (kindOf &. wordOf)) e.claim)
  , case (row.value, e.value) of
      (Nothing, Unlinked _) -> holds (at "value") True
      (Just (Worth want), Reads got _) -> near (at "value") want got
      (want, got) -> expect (at "value") (T.pack (show want)) (T.pack (show got))
  , expect (at "unconfirmed") row.unconfirmed (e.confidence.refusesClaim || e.confidence.unconfirmed)
  , expect (at "conflicts") (length row.conflicts) (length e.conflicting)
  , expect (at "content") (maybe [] pure row.content) e.content
  , expect (at "spec") row.spec (Print e.function)
  , expect (at "stream") row.stream e.stream
  ]
  where at field = T.concat [name, ", ", row.todo, ": ", field]

-- | A row writes no word for a claim that the todo is open, so its @claimed@
-- does not tell that claim from no claim.
wordOf :: Text -> Text
wordOf kind = if kind == "open" then "" else kind

since :: Binding -> Text
since = \case
  StillOpen -> ""
  Done s -> said s
  Dropped s -> said s
  where said = isoText &. T.replace "T" " "
