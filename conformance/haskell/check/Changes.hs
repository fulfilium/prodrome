{-# LANGUAGE NoFieldSelectors #-}
-- | @change.py@: what a writer adds to a store (SPEC §3).
module Changes (changes) where

import Control.Monad.Trans.Class (lift)
import Control.Monad.Trans.State.Strict (runStateT)
import Data.List (mapAccumL)
import qualified Data.Map as M
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Dag
import Dags
import Env
import Event (event)
import Fold
import Form
import Literal
import Meaning
import Object (Genesis (..), Name, isLegacyRoot)
import Standing
import Store
import Term (closedOf)
import Todo
import Union
import Vector
import Verify (says, verify)

newtype Changes = Changes { cases :: [ChangeCase] }
  deriving (Generic) deriving anyclass (Written)

data ChangeCase = ChangeCase
  { name :: Text
  , dag :: Maybe Count
  , base :: [Stored]
  , steps :: [Step]
  , objects :: [Stored]
  , verify :: [Text]
  , at :: Time
  , prices :: [Price]
  } deriving (Generic, Written)

data Step = Step
  { op :: Op
  , genesis :: OrBlank Name
  , event :: Text
  , answer :: OrBlank Name
  , writes :: Bool
  } deriving (Generic, Written)

data Op = Append | Snapshot deriving (Eq, Show, Bounded, Enum)
instance Written Op where form = oneWord

data Price = Price
  { genesis :: OrBlank Name
  , todo :: Text
  , state :: Text
  , value :: Maybe Worth
  } deriving (Generic, Written)

-- | A case can start from a store of @dag.py@, so the check reads both files.
changes :: Literal -> Literal -> Check
changes dagFile file = check "change.py" ((,) <$> readAt form "" dagFile <*> readAt form "" file)
  \(Dags stores, Changes cases) -> concatMap (changeCase stores) cases

changeCase :: [DagCase] -> ChangeCase -> Check
changeCase stores c = check c.name (Right ()) \() -> concat
  [ concat answers
  , expect "objects" (dagOf c.objects) (held `M.difference` start)
  , expect "verify" (map Just c.verify) (map (.says) (verify todos policy (filesOf held)))
  , check "read" (readLog todos held) \l -> concat [price l g p | p <- c.prices, g <- writingInto held p.genesis]
  ]
  where
    start = dagOf (c.base ++ concat [store.objects | store <- stores, Just store.seed == c.dag])
    (held, answers) = mapAccumL perform start c.steps
    policy = reference ["triage"]
    now = Moment c.at policy
    price l g p =
      expect (p.todo <> ": state") p.state (stateOf (env.bindings p.todo))
        ++ concat [near (p.todo <> ": value") want worth | Just (Worth want) <- [p.value]]
      where
        env = environment l now g
        worth = closedOf (flatten l now (g, p.todo)) >>= \t -> meaning env t c.at

-- | The prodromes that a handle can write into. A handle that names none
-- writes into the legacy one where the store has it, or else into the only one.
writingInto :: Dag -> OrBlank Name -> [Name]
writingInto dag = \case
  OrBlank (Just g) -> [g]
  OrBlank Nothing -> case M.keys (M.filter isLegacyRoot dag) of
    g : _ -> [g]
    [] -> [g | (g, Is Genesis {}) <- M.toList dag]

-- | The graph after a step. A step that a writer refuses leaves the graph.
perform :: Dag -> Step -> (Dag, Check)
perform dag step = case writingInto dag step.genesis of
  [g] -> either (const (refused "a refusal")) added (runStateT (operation g) dag)
  _ -> refused "a refusal: the store holds several prodromes"
  where
    operation g = case step.op of
      Append -> lift (parsed event step.event) >>= append todos g
      Snapshot -> snapshot g
    added (name, dag') = (dag', answered (T.toLower (T.pack (show step.op))) (Just name) (dag' /= dag))
    refused what = (dag, answered what Nothing False)
    answered what name grew = expect what (step.answer, step.writes) (OrBlank name, grew)

stateOf :: [Binding] -> Text
stateOf = \case
  [Done _] -> "completed"
  [Dropped _] -> "cancelled"
  _ -> "open"
