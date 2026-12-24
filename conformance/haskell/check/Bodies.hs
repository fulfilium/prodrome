-- | @bodies.py@: the layers of each body, calls, and the gas of a chain.
module Bodies (bodiesFile) where

import qualified Data.Map as M
import Data.Maybe (listToMaybe)
import qualified Data.Text as T

import Body
import Env
import Form
import Literal
import Meaning
import Object (hexOf)
import Term
import Terms (near)
import Vector

bodiesOf :: [Body] -> Bodies
bodiesOf held = M.fromList [(hashOfLiteral (write bodyForm b), b) | b <- held]

bodiesFile :: Literal -> Check
bodiesFile file = check "bodies.py" (row "Expansions" ((,,) <$> get "bodies" (listOf bodyRow) <*> get "calls" (listOf raw) <*> get "gas" (listOf int)) file) $ \(bodies, calls, gases) ->
  let held = bodiesOf [b | (Right b, _) <- bodies]
   in concat [check "a body" b c | (b, c) <- bodies]
      ++ concatMap (callRow held) calls
      ++ expect "gas" gases doubled
  where
    bodyRow = row "BodyCase" $ do
      name <- get "name" str
      source <- get "body" str
      hash <- get "hash" str
      rows <- get "layers" (listOf (row "Layer" ((,) <$> get "own" str <*> get "hash" str)))
      pure (parsed bodyForm source, \body -> expect (name <> ".body") source (printed bodyForm body)
        ++ expect (name <> ".hash") hash (hashOfLiteral (write bodyForm body))
        ++ expect (name <> ".layers") rows [(hexOf own', h) | (own', h) <- layers (write bodyForm body)])

callRow :: Bodies -> Literal -> Check
callRow held literal = check "a call" (row "CallCase" ((,,,,,,) <$> get "why" str <*> get "term" str <*> get "hash" str <*> get "expanded" (optional str)
    <*> get "nodes" (optional int) <*> get "value" (optional num) <*> get "finding" (optional str)) literal) $ \(why, source, hash, expanded, nodes, value', finding) ->
  let place = T.take 60 why
   in check place (parsed term source) $ \t ->
        let e = expand held limitByDefault t
            found = findingsIn e
         in expect "print" source (printed form t) ++ expect "hash" hash (hashOf t)
            ++ expect "finding" finding (says <$> listToMaybe found)
            ++ [o | Just print' <- [expanded], o <- expect "expanded" (Just print') (printed form <$> closedOf e)]
            ++ expect "nodes" nodes (if null found then Just (gas (plainOf held t)) else Nothing)
            ++ (if null found then near "value" value' (closedOf e >>= \c -> meaning nothingBound c 0) else [])

-- | The doubling chain on one node: @d0@ is the complement, and
-- @d(k+1)(x) = dk(dk(x))@.
doubled :: [Integer]
doubled = [gas (plainOf held (Term (Call (Digest (hashOfLiteral d)) [ATerm (flat 0.5)]))) | d <- chain]
  where
    held = bodiesOf [b | Right b <- map admitBody chain]
    chain = take 7 (iterate twice complement)
    complement = Apply "Gate" [(Just "gate", x), (Just "body", Apply "Offset" [(Just "delta", Float (-1)), (Just "term", x)])]
    twice d = call d (call d x)
    call d a = Apply "Call" [(Just "definition", Str (hashOfLiteral d)), (Just "args", Tuple [a])]
    x = Apply "Arg" [(Just "index", Int 0), (Just "sort", Str "term")]
