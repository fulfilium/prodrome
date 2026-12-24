-- | How far the 65 samples of each window in the vectors are from the integral
-- that they stand for (SPEC §7, "Within"). It is a measurement and no check.
module Windows (furthest) where

import Data.List (maximumBy)
import Data.Ord (comparing)
import Data.Text (Text)
import qualified Data.Text as T

import Env (nothingBound)
import Form
import Literal
import Meaning (meaning)
import Term (Closed, Power (..), Tree (Term), Within (..))
import Terms
import Vector (Print (..))
import Window

-- | A window of a term at an instant: its samples and its integral.
data Gap = Gap { sampled, integral :: Rational, read' :: Closed, at :: Time }

furthest :: Literal -> Either Why Text
furthest file = do
  Fpl cases <- readAt form "" file
  let gaps =
        [ Gap sampled integral t now
        | FplCase { term = Print t', samples } <- cases
        , (w, p, inner) <- windows t'
        , let t = Term (Within w (Power p) inner)
        , Sample now _ <- samples
        , Just sampled <- [meaning nothingBound t now]
        , Just integral <- [whole w p inner now] ]
      size gap = abs (gap.sampled - gap.integral)
      most = maximumBy (comparing size) gaps
      number x = T.pack (renderFloat (fromRational x))
  pure $ T.concat
    [ T.pack (show (length gaps)), " windows read, and the samples are at most ", number (size most)
    , " from the integral: ", number most.sampled, " for ", number most.integral
    , " at ", render (DateTime most.at), " in ", printed form most.read' ]
