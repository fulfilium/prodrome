-- | How far the 65 samples of each window in the vectors are from the integral
-- that they stand for (SPEC §7, "Within"). It is a measurement and no check.
module Windows (furthest) where

import Data.List (maximumBy)
import Data.Ord (comparing)
import Data.Text (Text)
import qualified Data.Text as T

import Env (nothingBound)
import Form (Written (form), printed)
import Literal
import Meaning
import Term (Power (..), Tree (Term), Within (..))
import Terms (fplSamples)
import Window

furthest :: Literal -> Either Why Text
furthest file = do
  cases <- fplSamples file
  let gaps = [ (abs (sampled - integral), sampled, integral, t, now)
             | (whole', nows) <- cases, (w, p, inner) <- windows whole', let t = Term (Within w (Power p) inner), now <- nows
             , Just sampled <- [meaning nothingBound t now], Just integral <- [whole w p inner now] ]
      (gap, sampled, integral, t, now) = maximumBy (comparing (\(g, _, _, _, _) -> g)) gaps
      number x = T.pack (renderFloat (fromRational x))
  pure (T.concat [T.pack (show (length gaps)), " windows read, and the samples are at most ", number gap, " from the integral: ", number sampled, " for ", number integral, " at ", render (DateTime now), " in ", printed form t])

