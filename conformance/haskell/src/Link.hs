-- | SPEC §7.2: references. A term that holds a reference is open, and a link
-- closes it over a set of prodromes.
--
-- The functions of a set are a graph that changes over time: at an instant, a
-- node reads the nodes that its piece in force names. 'standing' says how a
-- node stands in that graph at one instant. 'link' is the same as a function
-- of time: a closed term for each stretch that has one.
module Link
  ( Stores (..), Prodrome (..), prodrome, Home, Node, Standing (..), Missing (..), Linked
  , Step (..), How (..), Lack (..), Snapshot (..), Unsnapped (..)
  , link, linkTerm, standingAt, turns, envIn, inForce, functionOf, steps, loopPath, lacks
  , nodeName, genesisOf, snapshot
  ) where

import Data.Foldable (fold, toList)
import Data.List (nub)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (fromMaybe, isJust)
import Data.SOP (All)
import qualified Data.Set as S
import Data.Text (Text)

import Body (Bodies, expand)
import Chain
import Env
import Flow
import Form (form, printed)
import Hex
import Literal
import Meaning (axis)
import Object (Name)
import Term
import Union (Union, split, type (:<))

-- | The prodromes of a reading, each by its genesis, and the names that a host
-- declares for them.
data Stores = Stores { prodromes :: Map Home Prodrome, names :: Map Text Name }

-- | The function of each node, with its calls expanded, and what is known of
-- each node's state.
data Prodrome = Prodrome { functions :: Map Text Expanded, env :: Env }

-- | A prodrome, with each call read over the prodrome's own bodies.
prodrome :: Integer -> Bodies -> Env -> Map Text Term -> Prodrome
prodrome limit bodies known specs = Prodrome (expand bodies limit <$> specs) known

-- | The genesis of a prodrome. The legacy chain has none.
type Home = Maybe Name

type Node = (Home, Text)

-- | A closed term, no value because the node reads itself, or no answer.
data Standing = Closed Closed | OnLoop | Unknown Missing deriving (Eq, Show)

-- | Why a node does not link: the nodes that no prodrome of the set holds, the
-- calls that did not expand, and whether the term would be too deep.
data Missing = Missing { nodes :: [Node], calls :: [Finding], tooDeep :: Bool } deriving (Eq, Show)

-- | The standing from each instant on. The first stretch has no start.
type Linked = [(Maybe Time, Standing)]

-- * The walk

-- | A read of another node at the same instant, or at some other instant. A
-- moved read reads every piece of its target.
data How = SameInstant | Moved deriving (Eq, Ord, Show)

data Step = Step { to :: Node, how :: How } deriving (Eq, Ord, Show)

-- | A qualified reference that names no node of the set: the set lacks the
-- store, or the store lacks the entity.
data Lack = LacksStore Text Text | LacksEntity Home Text deriving (Eq, Ord, Show)

-- | What a leaf of a function names.
data Target = Held Node | Unheld Node | Failed Finding | Lacked Lack

-- | A layer, with how it reads each child.
readings :: Union Kernel a -> Union Kernel (How, a)
readings = \case
  Is (After x anchor t pending needs) -> Is (After x anchor (Moved, t) (SameInstant, pending) needs)
  Is (Recur x anchor t pending) -> Is (Recur x anchor (Moved, t) (SameInstant, pending))
  l@(Is (Shift _ _)) -> (Moved,) <$> l
  l@(Is (Within {})) -> (Moved,) <$> l
  l@(Is (Periodic {})) -> (Moved,) <$> l
  l -> (SameInstant,) <$> l

-- | What the piece in force at an instant names, in the order of the fields.
-- Without an instant, every piece is in force.
targets :: Stores -> Home -> Maybe Time -> Expanded -> [(How, Target)]
targets stores home = go
  where
    go when (Tree layer) = case targetOf stores home layer of
      Left target -> [(maybe Moved (const SameInstant) when, target)]
      Right (Is (Piecewise h (Rising ps))) ->
        concatMap (go when) (maybe (h : map (.term) ps) (\s -> [inForce s h ps]) when)
      Right kernel -> concat
        [ go (case how of { Moved -> Nothing; SameInstant -> when }) t
        | (how, t) <- toList (readings kernel) ]

-- | A layer names something outside the term, or it is a layer of a closed one.
targetOf :: Stores -> Home -> Union (Unexpanded : Ref : RefIn : Kernel) a -> Either Target (Union Kernel a)
targetOf stores home layer = do
  open <- onLeft (\(Unexpanded finding) -> Failed finding) (split layer)
  qualified <- onLeft (\(Ref (TodoId x)) -> own (home, x)) (split open)
  onLeft (\(RefIn (TodoId s) (Segment x)) -> foreign' s x (genesisOf stores s))
    (split qualified)
  where
    onLeft f = either (Left . f) Right
    own y = if held y then Held y else Unheld y
    foreign' s x g
      | M.notMember g (prodromes stores) = Lacked (LacksStore s x)
      | held (g, x) = Held (g, x)
      | otherwise = Lacked (LacksEntity g x)
    held (g, x) = maybe False (M.member x . functions) (M.lookup g (prodromes stores))

-- | The genesis that a qualified reference names: by the name that a host
-- declares, or by its hash. No prodrome is under a text that is neither.
genesisOf :: Stores -> Text -> Home
genesisOf stores s = Just (M.findWithDefault (Hex s) s (names stores))

envIn :: Stores -> Home -> Env
envIn stores g = maybe nothingBound env (M.lookup g (prodromes stores))

inForce :: Time -> a -> [Piece a] -> a
inForce s h ps = maybe h (.term) (lastBy (.at) s ps)

-- | The function of a node. A node that the set does not hold has the function
-- of a node that nothing demands.
functionOf :: Stores -> Node -> Expanded
functionOf stores (g, x) = fromMaybe absent (M.lookup g (prodromes stores) >>= M.lookup x . functions)

-- | The first steps of the walk of a term of a prodrome, and its lacks among
-- them.
steps :: Stores -> Home -> Time -> Expanded -> [Either Lack Step]
steps stores home s t = [e | (r, target) <- targets stores home (Just s) t, e <- case target of
  Held y -> [Right (Step y r)]
  Unheld y -> [Right (Step y r)]
  Lacked l -> [Left l]
  Failed _ -> []]

-- | What the function of a node reads: at the instant, or at any instant where
-- the step to the node moves it.
onward :: Stores -> Time -> Step -> [(How, Target)]
onward stores s (Step y r) = targets stores (fst y) (if r == Moved then Nothing else Just s) (functionOf stores y)

-- | The path of one loop through a node: the walk to where it first returns.
loopPath :: Stores -> Node -> Time -> Maybe [Step]
loopPath stores x s = either Just (const Nothing) (visit [] S.empty (Step x SameInstant))
  where
    visit chain seen step = go seen [Step z r | (r, Held z) <- onward stores s step]
      where
        go seen' [] = Right seen'
        go seen' (next : rest)
          | to next == x = Left (reverse (next : chain))
          | S.member next seen' = go seen' rest
          | otherwise = visit (next : chain) (S.insert next seen') next >>= (`go` rest)

-- | Every leaf that the walk of a node meets and that is no node. The walk
-- does not enter, at the same instant, a node that is on a loop there.
met :: Stores -> Node -> Time -> [Target]
met stores x s = snd (visit S.empty (Step x SameInstant))
  where
    visit seen step = foldl next (seen, []) (onward stores s step)
    next (seen, found) = \case
      (r, Held z) | S.member step seen || r == SameInstant && isJust (loopPath stores z s) -> (seen, found)
                  | otherwise -> (found ++) <$> visit (S.insert step seen) step
                  where step = Step z r
      (_, target) -> (seen, found ++ [target])

lacks :: Stores -> Node -> Time -> [Lack]
lacks stores x s = nub [l | Lacked l <- met stores x s]

-- * The link

-- | The case of a node at an instant, where a term is still to be built.
data Case = OfTerm | OfLoop | OfMissing [Node] [Finding] deriving Eq

caseAt :: Stores -> Node -> Time -> Case
caseAt stores x s
  | isJust (loopPath stores x s) = OfLoop
  | null unheld && null failed = OfTerm
  | otherwise = OfMissing (distinct unheld) (nub failed)
  where
    leaves = met stores x s
    unheld = [y | Unheld y <- leaves]
    failed = [f | Failed f <- leaves]

-- | A stretch of time: its start, and the start of the next.
type Stretch = (Maybe Time, Maybe Time)

always :: Stretch
always = (Nothing, Nothing)

link :: Stores -> Node -> Linked
link stores x = linkOver stores x always

-- | The link of a term that is no node's function. No reference names the empty
-- id, so the term is the function of a node that nothing reads.
linkTerm :: Stores -> Home -> Expanded -> Linked
linkTerm stores g t = link stores { prodromes = M.insertWith (const more) g alone (prodromes stores) } (g, "")
  where
    more p = p { functions = M.insert "" t (functions p) }
    alone = Prodrome (M.singleton "" t) nothingBound

-- | The link of a node over a stretch. The walk is the same between two knots
-- of the functions that it reaches, so one instant answers for each part.
linkOver :: Stores -> Node -> Stretch -> Linked
linkOver stores x stretch = concatMap settle (runs [(part, caseAt stores x (someInstant part)) | part <- parts])
  where
    function = functionOf stores x
    parts = divide stretch (knots stores x)
    settle (run, OfLoop) = [(fst run, OnLoop)]
    settle (run, OfMissing ys fs) = [(fst run, Unknown (Missing ys fs False))]
    settle (run, OfTerm) = case close stores (fst x) run function of
      Just t | depth t <= deepest -> [(fst run, Closed t)]
      _ -> case divide run (knots stores x) of
        [_] -> [(fst run, Unknown (Missing [] [] True))]
        smaller -> concat [settle (part, OfTerm) | part <- smaller]

-- | The parts of a stretch between some instants.
divide :: Stretch -> [Time] -> [Stretch]
divide (lo, hi) ts = zip (lo : inner) (inner ++ [hi])
  where inner = [Just t | t <- ts, maybe True (< t) lo, maybe True (> t) hi]

runs :: Eq a => [(Stretch, a)] -> [(Stretch, a)]
runs ((s, a) : (s', a') : rest) | a == a' = runs (((fst s, snd s'), a) : rest)
runs (r : rest) = r : runs rest
runs [] = []

someInstant :: Stretch -> Time
someInstant = \case (Just lo, _) -> lo; (_, Just hi) -> hi - 1; _ -> 0

-- | The knots of every function that a node reaches.
knots :: Stores -> Node -> [Time]
knots stores x = reached stores x & concatMap (functionOf stores &. starts) & distinct

-- | The start of each piece in a term.
starts :: (Piecewise :< fs, All Functor fs, All Foldable fs) => Tree fs -> [Time]
starts = cata \case { l@(Is (Piecewise _ ps)) -> ((.at) <$> toList ps) <> fold l; l -> fold l }

-- | A node and every node that some piece of its function reaches.
reached :: Stores -> Node -> [Node]
reached stores x = go [x] [x]
  where
    go seen = \case
      [] -> reverse seen
      y : rest -> go (reverse new ++ seen) (rest ++ new)
        where
          new = nub [z | (_, Held z) <- everywhere, z `notElem` seen]
          everywhere = targets stores (fst y) Nothing (functionOf stores y)

-- | A function over a stretch, with each reference replaced by the term of its
-- target: over the same stretch, or over all of time where the read is moved.
-- 'Nothing' where some part of a target has no term.
close :: Stores -> Home -> Stretch -> Expanded -> Maybe Closed
close stores home = go
  where
    go stretch (Tree layer) = case targetOf stores home layer of
      Left (Held y@(g, _)) | Is (RefIn _ _) <- layer -> compile (envIn stores g) <$> functionOver stretch y
                           | otherwise -> functionOver stretch y
      Left (Lacked _) -> Just absent
      Left (Unheld _) -> Nothing
      Left (Failed _) -> Nothing
      Right (Is (Piecewise h (Rising ps))) ->
        schedule =<< sequence
          [ (fst part,) <$> go part (inForce (someInstant part) h ps)
          | part <- divide stretch (map (.at) ps) ]
      Right kernel -> Tree <$> traverse
        (\(how, t) -> go (case how of { Moved -> always; SameInstant -> stretch }) t)
        (readings kernel)
    functionOver stretch y = schedule =<< traverse (traverse closed) (linkOver stores y stretch)
    closed = \case { Closed t -> Just t; OnLoop -> Just absent; Unknown _ -> Nothing }

schedule :: [(Maybe Time, Closed)] -> Maybe Closed
schedule = \case
  (_, t) : rest -> Just (piecewise t [Piece at u | (Just at, u) <- rest])
  [] -> Nothing

standingAt :: Linked -> Time -> Standing
standingAt linked s = last [standing | (lo, standing) <- linked, maybe True (<= s) lo]

-- | The instants at which a link can turn to another term.
turns :: Linked -> [Time]
turns linked = distinct (concat [toList lo ++ inside standing | (lo, standing) <- linked])
  where inside = \case { Closed t -> starts t; OnLoop -> []; Unknown _ -> [] }

-- | The name of a node, as a reader in one prodrome says it.
nodeName :: Home -> Node -> Text
nodeName home (g, x) = if g == home then x else foldMap digits g <> "/" <> x

-- * Snapshots

-- | The function of time that a node reads, as a term without a reference, the
-- lacks with the first instant of each, and the nodes read.
data Snapshot = Snapshot { taken :: Closed, lacking :: [(Lack, Time)], reads' :: [Node] } deriving (Eq, Show)

data Unsnapped = SnapLoop (Maybe Time) | SnapUnlinked (Maybe Time) Missing | SnapDeep Int | Unprintable Why | Nests Int
  deriving (Eq, Show)

snapshot :: Stores -> Node -> Either Unsnapped Snapshot
snapshot stores x@(g, _) = do
  stretches <- traverse closed (link stores x)
  let whole = fromMaybe absent (schedule stretches)
      print' = printed form whole
  case () of
    _ | depth whole > deepest -> Left (SnapDeep (depth whole))
      | Left why <- parse print' -> Left (Unprintable why)
      | Right literal <- parse print', nests literal > 126 -> Left (Nests (nests literal))
      | otherwise -> Right (Snapshot whole missing (reached stores x))
  where
    closed = \case
      (lo, Closed t) -> Right (lo, resolve (envIn stores g) t)
      (lo, OnLoop) -> Left (SnapLoop lo)
      (lo, Unknown why) -> Left (SnapUnlinked lo why)
    instants = fst axis : knots stores x
    missing = firsts [(l, s) | s <- instants, l <- lacks stores x s]
    firsts rows = [(l, s) | (l, s) : _ <- [filter ((== l) . fst) rows | l <- nub (map fst rows)]]
