{-# LANGUAGE JavaScriptFFI #-}

-- | The export of a module that holds one replica: from an instant and some more
-- prints, the list of the replica's todos.
module ReplicaExport () where

import Data.IORef
import qualified Data.Text as T
import GHC.Wasm.Prim (JSString (..), fromJSString, toJSString)
import System.IO.Unsafe (unsafePerformIO)

import Replica

foreign export javascript "asked sync" askedJS :: JSString -> JSString -> IO JSString

-- | The replica between two calls of the page.
page :: IORef Replica
page = unsafePerformIO (newIORef empty)
{-# NOINLINE page #-}

-- | Prints or an instant that do not parse are an exception that the caller
-- catches, and the replica stays as it is.
askedJS :: JSString -> JSString -> IO JSString
askedJS at prints = do
  replica <- readIORef page
  (out, replica') <- either (ioError . userError . T.unpack) pure (asked (text at) (text prints) replica)
  writeIORef page replica'
  pure (toJSString (T.unpack out))
  where text = T.pack . fromJSString
