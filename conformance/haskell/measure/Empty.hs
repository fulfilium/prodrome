{-# LANGUAGE JavaScriptFFI, TemplateHaskell #-}

-- | A module that does nothing: its size is the size of the runtime that each
-- module of this compiler holds. Its one Template Haskell splice shows that the
-- WebAssembly backend runs splices.
module Empty () where

import Language.Haskell.TH (Exp (LitE), Lit (StringL))

import GHC.Wasm.Prim (JSString (..), toJSString)

foreign export javascript "nothing sync" nothingJS :: IO JSString

nothingJS :: IO JSString
nothingJS = pure (toJSString $(pure (LitE (StringL "nothing"))))
