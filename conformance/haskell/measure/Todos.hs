{-# LANGUAGE JavaScriptFFI #-}

-- | The smallest export of a module for a browser: from the prints of a store
-- and an instant, the todos of the store with their values, in list order.
module Todos (answered) where

import qualified Data.Text as T
import GHC.Wasm.Prim (JSString (..), fromJSString, toJSString)

import Answers

foreign export javascript "todos sync" todosJS :: JSString -> JSString -> IO JSString

todosJS :: JSString -> JSString -> IO JSString
todosJS = answered List

-- | The answer as a JavaScript string. A store or an instant that does not
-- parse is an exception that the caller catches.
answered :: Question -> JSString -> JSString -> IO JSString
answered question store at = either (ioError . userError . T.unpack) (pure . toJSString . T.unpack) (answer question (text at) (text store))
  where text = T.pack . fromJSString
