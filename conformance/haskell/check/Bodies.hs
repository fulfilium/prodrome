{-# LANGUAGE NoFieldSelectors #-}
-- | @bodies.py@: the layers of each body, calls, and the gas of a chain.
module Bodies (expansions) where

import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import Data.Text (Text)
import qualified Data.Text as T
import GHC.Generics (Generic)

import Body
import Env
import Flow
import Form
import Hashes (Layer, layersOf)
import Hex
import Literal
import Meaning
import Object (Name)
import Term
import Vector

data Expansions = Expansions { bodies :: [BodyCase], calls :: [CallCase], gas :: [Count] }
  deriving (Generic, Written)

data BodyCase = BodyCase { name :: Text, body :: Text, hash :: Name, layers :: [Layer] }
  deriving (Generic, Written)

-- | A call: what it expands to and the value of that, or the first finding.
data CallCase = CallCase
  { why :: Text
  , term :: Text
  , hash :: Name
  , expanded :: Maybe Text
  , nodes :: Maybe Count
  , value :: Maybe Double
  , finding :: Maybe Text
  } deriving (Generic, Written)

expansions :: Literal -> Check
expansions = rows @Expansions "bodies.py" \file ->
  let held = bodiesOf [b | c <- file.bodies, Right b <- [parsed form c.body]] in concat
    [ concatMap bodyCase file.bodies
    , concatMap (callCase held) file.calls
    , expect "gas" file.gas (Count <$> doubled)
    ]

bodyCase :: BodyCase -> Check
bodyCase c = check "a body" (parsed (form @Body) c.body) \body -> concat
  [ expect (c.name <> ".body") c.body (printed form body)
  , expect (c.name <> ".hash") c.hash (hashOfLiteral (write form body))
  , expect (c.name <> ".layers") c.layers (layersOf (write form body))
  ]

callCase :: Bodies -> CallCase -> Check
callCase held c = check (T.take 60 c.why) (parsed term c.term) \t ->
  let e = expand held limitByDefault t
      found = findingsIn e
  in concat
    [ expect "print" c.term (printed form t)
    , expect "hash" c.hash (hashOf t)
    , expect "finding" c.finding (says <$> listToMaybe found)
    , [o | Just _ <- [c.expanded], o <- expect "expanded" c.expanded (printed form <$> closedOf e)]
    , expect "nodes" (toInteger <$> c.nodes) (if null found then Just (gas (plainOf held t)) else Nothing)
    , [o | null found, o <- near "value" c.value (closedOf e >>= \closed -> meaning nothingBound closed 0)]
    ]

bodiesOf :: [Body] -> Bodies
bodiesOf held = M.fromList [(hashOfLiteral (write form b), b) | b <- held]

-- | The gas of a doubling chain on one node: @d0@ is the complement, and
-- @d(k+1)(x) = dk(dk(x))@.
doubled :: [Integer]
doubled = chain &> \d -> gas (plainOf held (Term (Call (Digest (hashOfLiteral d)) [ATerm (flat 0.5)])))
  where
    held = bodiesOf [b | Right b <- map admitBody chain]
    chain = take 7 (iterate twice complement)
    complement = Apply "Gate" [(Just "gate", x), (Just "body", Apply "Offset" [(Just "delta", Float (-1)), (Just "term", x)])]
    twice d = call d (call d x)
    call d a = Apply "Call" [(Just "definition", Str (digits (hashOfLiteral d))), (Just "args", Tuple [a])]
    x = Apply "Arg" [(Just "index", Int 0), (Just "sort", Str "term")]
