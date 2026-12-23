{-# LANGUAGE JavaScriptFFI #-}

-- | The two other questions of the measurement, beside 'Todos'.
module Questions () where

import qualified Data.Text as T
import GHC.Wasm.Prim (JSString (..), fromJSString)

import Answers
import Todos (answered)

foreign export javascript "hashes sync" hashesJS :: JSString -> JSString -> IO JSString
foreign export javascript "series sync" seriesJS :: JSString -> JSString -> JSString -> IO JSString

hashesJS :: JSString -> JSString -> IO JSString
hashesJS = answered Hashes

seriesJS :: JSString -> JSString -> JSString -> IO JSString
seriesJS store at todo = answered (SeriesOf (T.pack (fromJSString todo))) store at
