-- | SPEC §6.1: the environment, which is what a term reads of the world.
module Env (Env (..), Binding (..), nothingBound) where

import Data.Text (Text)
import Literal (Time)

-- | How the state of a todo stands. A todo in a conflict has several.
data Binding = StillOpen | Done Time | Dropped Time deriving (Eq, Ord, Show)

-- | The bindings of a todo, none where it is open and nothing conflicts, and
-- the instants at which someone tended it, in order.
data Env = Env { bindings :: Text -> [Binding], tendings :: Text -> [Time] }

nothingBound :: Env
nothingBound = Env (const []) (const [])
