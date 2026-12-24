-- | SPEC §3, @verify@ and @verify_prints@: what a store on disk breaks.
--
-- A store is its files. A finding is a kind and the names that it is about, and
-- for a person also a sentence. Each rule is a function that gives its
-- findings, and 'verify' lists the rules in the order that it reports them.
module Verify (Entry (..), Files, Finding (..), short, verify, verifyPrints, wellNamed) where

import qualified Data.ByteString as B
import Data.Either (partitionEithers)
import Data.Foldable (toList)
import Data.Map (Map)
import qualified Data.Map as M
import Data.Maybe (isJust, mapMaybe)
import qualified Data.Set as S
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (decodeUtf8')
import GHC.Generics (Generic)

import Dag
import Ed25519
import Flow
import Fold
import Form
import Hex
import Literal
import Object
import Standing
import Union

data Entry = Bytes B.ByteString | Directory
type Files = Map Text Entry

-- | A sentence that quotes a path of the host is left out.
data Finding = Finding { kind :: Text, names :: [Text], says :: Maybe Text }
  deriving (Eq, Show)

short :: Finding -> Text
short f = T.unwords (f.kind : f.names)

-- | A finding about objects, and one about a file.
finding :: Text -> [Name] -> [Text] -> Finding
finding kind about sentence = Finding kind (map digits about) (Just (T.concat sentence))

fileFinding :: Text -> Text -> [Text] -> Finding
fileFinding kind path sentence = Finding kind [path] (Just (T.concat sentence))

garbage :: Text -> Finding
garbage path = fileFinding "garbage" path
  [ path, " is not an object: a temp an interrupted write left, or a stray (SPEC §3); delete it" ]

-- * The files

inside :: Text -> Files -> [(Text, Entry)]
inside directory files =
  [ (file, entry)
  | (path, entry) <- M.toAscList files
  , Just file <- [T.stripPrefix (directory <> "/") path] ]

textAt :: Files -> Text -> Maybe Text
textAt files path = M.lookup path files >>= \case
  Bytes bytes -> either (const Nothing) Just (decodeUtf8' bytes)
  Directory -> Nothing

wellNamed :: Text -> Maybe Name
wellNamed = T.stripSuffix ".py" &. (>>= hexIn)

-- | Read each file of @objects/@: the hash, then the text, then the parse.
readObjects :: (Text -> Either Why a) -> Files -> ([Finding], [(Name, a)])
readObjects reader files = case M.lookup "objects" files of
  Just (Bytes _) -> ([Finding "io" [] Nothing], [])
  _ -> partitionEithers (map one (inside "objects" files))
  where
    one (file, entry) = case wellNamed file of
      Nothing -> Left (garbage ("objects/" <> file))
      Just n -> (,) n <$> held n entry

    held n = \case
      Directory -> broken n "unread-io" " could not be read"
      Bytes bytes
        | hashOfBytes bytes /= n ->
            broken n "tampered" " does not hash to its filename (tampered/corrupt)"
        | otherwise -> case reader <$> decodeUtf8' bytes of
            Left _ -> broken n "not-text" " failed to parse: not UTF-8"
            Right (Left why) -> broken n "unparsed" (" failed to parse: parse_literal: " <> why)
            Right (Right a) -> Right a

    broken n kind why = Left (finding kind [n] ["object ", digits n, why])

-- | Law 1 over a directory, for objects of any schema.
verifyPrints :: Files -> [Finding]
verifyPrints files = bad ++
  [ finding "uncanonical" [n]
      [ "object ", digits n, " parses, and its bytes are not the canonical print of what it "
      , "parses to (SPEC §2, law 1)" ]
  | (n, (source, literal)) <- held, render literal /= source ]
  where (bad, held) = readObjects (\source -> (,) source <$> parse source) files

-- | Objects that a reader takes whole or not at all.
newtype Group = Group { members :: Names 2 Name } deriving (Generic)
instance Written Group

-- * The rules

verify :: Eq r => Schema e r -> Policy -> Files -> [Finding]
verify s trusted files = concat
  [ bad
  , strays
  , leftovers files
  , quarantined files
  , missing (map (.names) bad & concat) groups files store
  , concat [rule n o | (n, o) <- M.toAscList store.dag, rule <- eachObject]
  , concat [rule n e | n <- placed, Just e <- [M.lookup n store.written], rule <- eachWrite]
  , unignored files
  , staleHeads files store.dag
  , manifested files
  ]
  where
    (bad, held) = readObjects readObject files
    readObject source = do
      o <- parsed object source
      (,) o <$> traverse (readAt s.events "") (eventOf o)
    (strays, groups) = partitionEithers (map readGroup (inside "groups" files))
    store = storeOf held

    eachObject =
      [ stranger store, crossing store, foreign' s store, redundant store, incomplete store
      , forged, unsigned s store, unmet s store ]
    -- The two rules that compare a write with all that it rests on.
    eachWrite = [dated s trusted store, falls s store]
    placed = either (const []) id (linear (historyWith groups store.dag))

readGroup :: (Text, Entry) -> Either Finding [Name]
readGroup (file, entry)
  | Bytes bytes <- entry
  , Right source <- decodeUtf8' bytes
  , wellNamed file == Just (sha256 source)
  , Right group@(Group members) <- parsed form source
  , printed form group == source = Right (toList members)
  | otherwise = Left (garbage ("groups/" <> file))

-- | The objects that the store holds, as the rules read them.
data Store e = Store
  { dag :: Dag
  , written :: Map Name e        -- ^ the event of each object that holds one
  , rests :: Above               -- ^ what each object rests on
  , root :: Name -> Maybe Name   -- ^ the genesis of an object
  }

storeOf :: [(Name, (Object, Maybe e))] -> Store e
storeOf held = Store { dag, written = M.mapMaybe snd (M.fromList held), rests = above dag, root = rootOf dag }
  where dag = M.fromList held & M.map fst

-- | The events that an object rests on.
before :: Store e -> Name -> [(Name, e)]
before store n = M.toAscList (M.restrictKeys store.written (beneath store.rests n))

-- * What the files leave out

missing :: [Text] -> [[Name]] -> Files -> Store e -> [Finding]
missing bad groups files store = map one (distinct absent)
  where
    absent = filter (`M.notMember` store.dag) (concatMap parentsOf store.dag ++ concat groups)
    unread = bad ++ [digits n | (file, _) <- inside "quarantine" files, Just n <- [wellNamed file]]
    -- The reason that an unread parent has is a second telling of its finding.
    one p
      | digits p `elem` unread = Finding "broken" [digits p] Nothing
      | otherwise = finding "broken" [p] ["chain broke at ", digits p, ": missing object ", digits p]

leftovers :: Files -> [Finding]
leftovers files =
  [ fileFinding "leftover" shown
      [ shown, " is left from before tips were derived (SPEC §3): nothing reads it, delete it" ]
  | (shown, path) <- [("HEAD", "HEAD"), ("refs/", "refs")]
  , M.member path files || not (null (inside path files)) ]

quarantined :: Files -> [Finding]
quarantined files =
  [ fileFinding "quarantined" path
      [ path, " failed its hash and was set aside (SPEC §3): restore the object from a replica, "
      , "then delete this file" ]
  | (file, _) <- inside "quarantine" files, let path = "quarantine/" <> file ]

-- * What an object rests on

stranger :: Store e -> Name -> Object -> [Finding]
stranger store n o =
  [ finding "stranger" [n, g]
      [ "object ", digits n, " names genesis ", digits g
      , ", which the store does not hold as a genesis (SPEC §3)" ]
  | Of g <- [prodromeOf o], not (any starts (M.lookup g store.dag)) ]

-- | An object that rests on one of another prodrome.
crossing :: Store e -> Name -> Object -> [Finding]
crossing store n o =
  [ finding "crossing" [n, p]
      ["object ", digits n, " rests on ", digits p, ", of another genesis (SPEC §3)"]
  | Of g <- [prodromeOf o]
  , p <- toList o, p /= g, M.member p store.dag, store.root p /= store.root n ]

foreign' :: Schema e r -> Store e -> Name -> Object -> [Finding]
foreign' s store n o =
  [ finding "foreign" [n, d]
      [ "change ", digits n, " depends on ", digits d
      , ", which is not a write to its entity (SPEC §3)" ]
  | Is (Change _ ds _) <- [o], d <- toList ds, M.member d store.dag, about d /= about n ]
  where about name = s.entity <$> M.lookup name store.written

redundant :: Store e -> Name -> Object -> [Finding]
redundant store n o =
  [ finding "redundant" [n, d, d']
      [ "change ", digits n, " depends on ", digits d, ", which its dep ", digits d'
      , " already rests on (SPEC §3)" ]
  | Is (Change _ ds _) <- [o], d <- toList ds
  , d' : _ <- [filter (beneath store.rests &. S.member d) (toList ds)] ]

incomplete :: Store e -> Name -> Object -> [Finding]
incomplete store n o =
  [ finding "incomplete" [n, t]
      [ "snapshot ", digits n, " attests ", digits t, ", which the store does not hold (SPEC §3)" ]
  | Is Snapshot {} <- [o], t <- toList (beneath store.rests n), M.notMember t store.dag ]

-- | An event that names an object of another kind, or one that is not there.
unmet :: Schema e r -> Store e -> Name -> Object -> [Finding]
unmet s store n _ =
  [ finding "unmet" [n, cited]
      ["object ", digits n, ": the field ", field, " names ", digits cited, ", which ", why]
  | Just e <- [M.lookup n store.written]
  , (field, required, cited) <- s.cites e
  , let named = M.lookup cited store.dag
        why | isJust named = "is no " <> required <> " (SPEC §3)"
            | otherwise = "the store does not hold: an event not yet received (SPEC §3)"
  , fmap constructorOf (named >>= eventOf) /= Just required ]

-- * The signatures

forged :: Name -> Object -> [Finding]
forged n o =
  [ finding "forged" [n] ["signature ", digits n, " does not verify under its key (SPEC §3)"]
  | Is signed <- [o], not (holds signed) ]

-- | Whether a signature verifies under its key.
holds :: Signed Name -> Bool
holds (Signed name (Key key) signature) =
  verifies (bytesOf key) (signedBytes name) (bytesOf signature)

-- | SPEC §5: an event of an actor who has a key, without a proof. Each key
-- object of the store counts.
unsigned :: Schema e r -> Store e -> Name -> Object -> [Finding]
unsigned s store n _ =
  [ finding "unsigned" [n]
      [ "object ", digits n, " is ", who, "'s, who has a key, and no signature by a key of ", who
      , "'s proves it (SPEC §5)" ]
  | Just e <- [M.lookup n store.written]
  , let who = snd (s.stamped e)
        keys = [k | (_, KeyAdded _ who' k) <- here, who' == Actor who]
        revoked = [(r, k) | (r, KeyRevoked _ _ who' k) <- here, who' == Actor who]
        proves name signed = signed.object == n && signed.key `elem` keys && holds signed
          && and [name `S.member` beneath store.rests r | (r, k) <- revoked, k == signed.key]
  , not (null keys)
  , not (or [proves name signed | (name, Is signed) <- M.toList store.dag]) ]
  where
    here :: (shape :< Objects) => [(Name, shape Name)]
    here = [(name, o) | (name, Is o) <- M.toList store.dag, store.root name == store.root n]

-- * The events

dated :: Schema e r -> Policy -> Store e -> Name -> e -> [Finding]
dated s trusted store n e =
  [ finding "dated" [n]
      [ "untrusted event ", digits n, " is dated ", clock t, ", behind its predecessor ("
      , clock latest, ")" ]
  | let (t, who) = s.stamped e
  , not (trusted who)
  , times@(_ : _) <- [map (snd &. s.stamped &. fst) (before store n)]
  , let latest = maximum times, t < latest ]

falls :: Eq r => Schema e r -> Store e -> Name -> e -> [Finding]
falls s store n e =
  [ finding "below" [n]
      [ "write ", digits n, " falls below the reading of what it rests on, which an append refuses ("
      , s.called r, ": a write to an inflationary register must not fall below the reading it "
      , "supersedes); the reading is the greatest of all writes and does not descend (SPEC §6)" ]
  | r : _ <- [below s e [e' | (m, e') <- before store n, s.entity e' == s.entity e, store.root m == store.root n]] ]

-- * The files that are local to one machine, and the manifest

unignored :: Files -> [Finding]
unignored files =
  [ fileFinding "unignored" file
      [ file, " is local to one machine, and the store's .gitignore does not name it (SPEC §3): "
      , "add the line /", file ]
  | file <- [".heads", ".writes"], M.member file files, ("/" <> file) `notElem` ignored ]
  where ignored = foldMap T.lines (textAt files ".gitignore")

-- | The number of the objects and the tips, as the last write recorded them.
data Heads = Heads { count :: Count, tips :: Names 0 Name } deriving (Eq, Generic)
instance Written Heads

staleHeads :: Files -> Dag -> [Finding]
staleHeads files dag =
  [ fileFinding "stale-heads" ".heads"
      [ ".heads records (", counts recorded, "), and the store derives (", counts derived
      , "): a program changed objects/ without the store (SPEC §3); call `record_heads`, or "
      , "delete .heads" ]
  | Just source <- [textAt files ".heads"]
  , Right recorded <- [parsed form source], recorded /= derived ]
  where
    derived = Heads (fromIntegral (M.size dag)) (Names (tipsOf dag))
    counts h = T.pack ("objects: " ++ show h.count ++ ", tips: " ++ show (length h.tips))

manifested :: Files -> [Finding]
manifested files
  | M.notMember "index.json" files = []
  | Just listed <- textAt files "index.json" >>= manifest =
      [ finding "unlisted" [n] ["object ", digits n, " is not listed in index.json (SPEC §3)", again]
      | n <- present, n `notElem` listed ] ++
      [ finding "unheld" [n]
          ["index.json lists ", digits n, ", and objects/ does not hold it (SPEC §3)", again]
      | n <- listed, n `notElem` present ]
  | otherwise = [Finding "manifest" ["index.json"] Nothing]
  where
    present = mapMaybe (fst &. wellNamed) (inside "objects" files)
    again = ": write the manifest again with `prodrome manifest`"

-- | A JSON array of names.
manifest :: Text -> Maybe [Name]
manifest source = do
  inner <- between "[" "]" source
  if T.null inner then Just [] else traverse (quoted &. (>>= hexIn)) (T.splitOn "," inner)
  where
    between open close s = T.strip <$> (T.stripPrefix open (T.strip s) >>= T.stripSuffix close)
    quoted s = T.stripPrefix "\"" (T.strip s) >>= T.stripSuffix "\""

-- | An instant as a sentence shows it: @2026-10-01T08:00:00@.
clock :: Time -> Text
clock t = case T.pack . pad <$> civil t of
  y : mo : d : h : mi : sec : us -> T.concat ([y, "-", mo, "-", d, "T", h, ":", mi, ":", sec] ++ ["." <> T.justifyRight 6 '0' u | u <- us])
  _ -> ""
  where pad n = replicate (2 - length (show n)) '0' ++ show n
