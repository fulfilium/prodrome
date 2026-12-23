-- | SPEC §3, @verify@ and @verify_prints@: what a store on disk breaks.
--
-- A store is its files. A finding is a kind and the names that it is about, and
-- for a person also a sentence.
module Verify (Entry (..), Files, Finding (..), short, verify, verifyPrints, wellNamed) where

import qualified Data.ByteString as B
import Data.Either (partitionEithers)
import Data.List (nub, sort)
import qualified Data.Map as M
import Data.Maybe (mapMaybe, maybeToList)
import qualified Data.Set as S
import Data.Text (Text)
import qualified Data.Text as T
import Data.Text.Encoding (decodeUtf8')
import qualified Crypto.Hash.SHA256 as SHA256

import Dag
import Ed25519
import Fold
import Form
import Literal
import Object
import Standing

data Entry = Bytes B.ByteString | Directory
type Files = M.Map Text Entry

-- | A sentence that quotes a path of the host is left out.
data Finding = Finding { kind :: Text, names :: [Text], says :: Maybe Text } deriving (Eq, Show)

short :: Finding -> Text
short f = T.unwords (kind f : names f)

finding :: Text -> [Text] -> [Text] -> Finding
finding k ns sentence = Finding k ns (Just (T.concat sentence))

inside :: Text -> Files -> [(Text, Entry)]
inside directory files = [(file, entry) | (path, entry) <- M.toAscList files, Just file <- [T.stripPrefix (directory <> "/") path]]

wellNamed :: Text -> Maybe Name
wellNamed file = case T.stripSuffix ".py" file of Just n | isHex 64 n -> Just n; _ -> Nothing

-- | Read each file of @objects/@: the hash, then the text, then the parse.
readObjects :: (Text -> Either Why a) -> Files -> ([Finding], [(Name, a)])
readObjects reader files = case M.lookup "objects" files of
  Just (Bytes _) -> ([Finding "io" [] Nothing], [])
  _ -> partitionEithers (map one (inside "objects" files))
  where
    one (file, entry) = case (wellNamed file, entry) of
      (Nothing, _) -> Left (garbage ("objects/" <> file))
      (Just n, Directory) -> Left (finding "unread-io" [n] ["object ", n, " could not be read"])
      (Just n, Bytes bytes)
        | hexOf (SHA256.hash bytes) /= n -> Left (finding "tampered" [n] ["object ", n, " does not hash to its filename (tampered/corrupt)"])
        | otherwise -> case decodeUtf8' bytes of
            Left _ -> Left (finding "not-text" [n] ["object ", n, " failed to parse: not UTF-8"])
            Right source -> case reader source of
              Left why -> Left (finding "unparsed" [n] ["object ", n, " failed to parse: parse_literal: ", why])
              Right a -> Right (n, a)

garbage :: Text -> Finding
garbage path = finding "garbage" [path] [path, " is not an object: a temp an interrupted write left, or a stray (SPEC §3); delete it"]

-- | Law 1 over a directory, for objects of any schema.
verifyPrints :: Files -> [Finding]
verifyPrints files = bad ++
  [ finding "uncanonical" [n] ["object ", n, " parses, and its bytes are not the canonical print of what it parses to (SPEC §2, law 1)"]
  | (n, (source, literal)) <- held, render literal /= source ]
  where (bad, held) = readObjects (\source -> (,) source <$> parse source) files

verify :: Eq r => Schema e r -> Policy -> Files -> [Finding]
verify s trusted files = bad ++ groupsBad ++ aside ++ map missing (nub (sort absentNames)) ++ concatMap judge (M.keys dag) ++ concatMap ordered order' ++ local
  where
    (bad, held) = readObjects (\source -> parsed object source >>= \o -> (,) o <$> traverse (readAt (events s) "") (eventOf o)) files
    dag = M.fromList [(n, o) | (n, (o, _)) <- held]
    written = M.fromList [(n, e) | (n, (_, Just e)) <- held]
    order' = either (const []) id (linear (historyWith groups dag))
    over = above dag
    beneath n = [(m, e) | m <- S.toAscList (M.findWithDefault S.empty n over), Just e <- [M.lookup m written]]
    root = rootOf dag

    (groupsBad, groups) = partitionEithers
      [ case entry of
          Bytes bytes | Right source <- decodeUtf8' bytes, wellNamed file == Just (sha256 source)
                      , Right members <- parsed group source, printed group members == source -> Right members
          _ -> Left (garbage ("groups/" <> file))
      | (file, entry) <- inside "groups" files ]
    group = only "Group" (field "members" (namesForm 2) id)

    quarantined = [file | (file, _) <- inside "quarantine" files]
    unread = concatMap names bad ++ mapMaybe wellNamed quarantined
    absentNames = [p | p <- concatMap parentsOf (M.elems dag) ++ concat groups, M.notMember p dag]
    -- The reason that an unread parent has is a second telling of its finding.
    missing p
      | p `elem` unread = Finding "broken" [p] Nothing
      | otherwise = finding "broken" [p] ["chain broke at ", p, ": missing object ", p]
    aside =
      [ finding "leftover" [f] [f, " is left from before tips were derived (SPEC §3): nothing reads it, delete it"]
      | (f, path) <- [("HEAD", "HEAD"), ("refs/", "refs")], M.member path files || not (null (inside path files)) ] ++
      [ finding "quarantined" ["quarantine/" <> f] ["quarantine/", f, " failed its hash and was set aside (SPEC §3): restore the object from a replica, then delete this file"]
      | f <- quarantined ]

    judge n = concatMap ($ (n, dag M.! n)) [edges, signed, proof, unmet]
    -- The two rules that compare a write with all that it rests on.
    ordered n = concatMap ($ (n, dag M.! n)) [dated, falls]

    edges (n, o) = case o of
      Change g ds _ ->
        strange n g ++ concatMap (crossing n g) ds ++
        [ finding "foreign" [n, d] ["change ", n, " depends on ", d, ", which is not a write to its entity (SPEC §3)"]
        | d <- ds, M.member d dag, fmap (entity s) (M.lookup d written) /= fmap (entity s) (M.lookup n written) ] ++
        [ finding "redundant" [n, d, d'] ["change ", n, " depends on ", d, ", which its dep ", d', " already rests on (SPEC §3)"]
        | d <- ds, d' : _ <- [[d' | d' <- ds, d `S.member` M.findWithDefault S.empty d' over]] ]
      Snapshot g ts p -> strange n g ++ concatMap (crossing n g) (ts ++ maybeToList p) ++
        [ finding "incomplete" [n, t] ["snapshot ", n, " attests ", t, ", which the store does not hold (SPEC §3)"]
        | t <- S.toAscList (M.findWithDefault S.empty n over), M.notMember t dag ]
      KeyAdded g _ _ -> strange n g
      KeyRevoked g ds _ _ -> strange n g ++ concatMap (crossing n g) ds
      _ -> []
    strange n g =
      [ finding "stranger" [n, g] ["object ", n, " names genesis ", g, ", which the store does not hold as a genesis (SPEC §3)"]
      | not (isGenesis (M.lookup g dag)) ]
    isGenesis = \case Just (Genesis {}) -> True; Just (Sealed Nothing _) -> True; _ -> False
    crossing n g p =
      [ finding "crossing" [n, p] ["object ", n, " rests on ", p, ", of another genesis (SPEC §3)"]
      | M.member p dag, p /= g, root p /= root n ]

    verifiesAt (Signed o k sig) = verifies (asHex k) (signedBytes o) (asHex sig)
    verifiesAt _ = False
    signed (n, o) = case o of
      Signed {} | not (verifiesAt o) -> [finding "forged" [n] ["signature ", n, " does not verify under its key (SPEC §3)"]]
      _ -> []

    -- §5, a proof with every key object counted.
    keysOf g who = [k | (r, KeyAdded _ who' k) <- M.toList dag, root r == g, who' == who]
    proves n who (sn, Signed o k sig) = o == n && k `elem` keysOf (root n) who && verifiesAt (Signed o k sig)
      && and [sn `S.member` M.findWithDefault S.empty r over | (r, KeyRevoked _ _ who' k') <- M.toList dag, root r == root n, who' == who, k' == k]
    proves _ _ _ = False
    proof (n, _) =
      [ finding "unsigned" [n] ["object ", n, " is ", who, "'s, who has a key, and no signature by a key of ", who, "'s proves it (SPEC §5)"]
      | Just e <- [M.lookup n written], let who = snd (stamped s e), not (null (keysOf (root n) who)), not (any (proves n who) (M.toList dag)) ]

    dated (n, _) =
      [ finding "dated" [n] ["untrusted event ", n, " is dated ", clock t, ", behind its predecessor (", clock t', ")"]
      | Just e <- [M.lookup n written], let (t, who) = stamped s e, not (trusted who)
      , ts@(_ : _) <- [map (fst . stamped s . snd) (beneath n)], let t' = maximum ts, t < t' ]

    falls (n, _) =
      [ finding "below" [n] [ "write ", n, " falls below the reading of what it rests on, which an append refuses (", called s r
                            , ": a write to an inflationary register must not fall below the reading it supersedes); the reading is the greatest of all writes and does not descend (SPEC §6)"]
      | Just e <- [M.lookup n written], r : _ <- [below s e [v | (m, v) <- beneath n, entity s v == entity s e, root m == root n]] ]

    unmet (n, _) =
      [ finding "unmet" [n, cited] $ ["object ", n, ": the field ", f, " names ", cited] ++ case M.lookup cited dag of
          Nothing -> [", which the store does not hold: an event not yet received (SPEC §3)"]
          Just _ -> [", which is no ", required, " (SPEC §3)"]
      | Just e <- [M.lookup n written], (f, required, cited) <- cites s e
      , required `notElem` [c | Just (Apply c _) <- [eventOf =<< M.lookup cited dag]] ]

    -- The files that are local to one machine, and the manifest.
    local = concat
      [ [ finding "unignored" [f] [f, " is local to one machine, and the store's .gitignore does not name it (SPEC §3): add the line /", f]
        | f <- [".heads", ".writes"], M.member f files, ("/" <> f) `notElem` maybe [] T.lines (textAt ".gitignore") ]
      , [ finding "stale-heads" [".heads"] [".heads records (", counts c ts, "), and the store derives (", counts (toInteger (M.size dag)) (tipsOf dag)
                                          , "): a program changed objects/ without the store (SPEC §3); call `record_heads`, or delete .heads"]
        | Just source <- [textAt ".heads"], Right (c, ts) <- [parsed heads source], (c, ts) /= (toInteger (M.size dag), tipsOf dag) ]
      , case textAt "index.json" of
          Nothing -> [Finding "manifest" ["index.json"] Nothing | M.member "index.json" files]
          Just source -> case manifest source of
            Nothing -> [Finding "manifest" ["index.json"] Nothing]
            Just listed -> [ finding "unlisted" [n] ["object ", n, " is not listed in index.json (SPEC §3): write the manifest again with `prodrome manifest`"] | n <- present, n `notElem` listed ] ++
              [ finding "unheld" [n] ["index.json lists ", n, ", and objects/ does not hold it (SPEC §3): write the manifest again with `prodrome manifest`"] | n <- listed, n `notElem` present ]
      ]
    present = mapMaybe (wellNamed . fst) (inside "objects" files)
    textAt path = case M.lookup path files of Just (Bytes bytes) -> either (const Nothing) Just (decodeUtf8' bytes); _ -> Nothing
    counts c ts = T.concat ["objects: ", T.pack (show c), ", tips: ", T.pack (show (length ts))]
    heads = only "Heads" ((,) <$> field "count" integer fst <*> field "tips" (namesForm 0) snd)

-- | A JSON array of names.
manifest :: Text -> Maybe [Name]
manifest source = do
  inner <- T.stripPrefix "[" (T.strip source) >>= T.stripSuffix "]"
  if T.null (T.strip inner) then Just [] else traverse (name . T.strip) (T.splitOn "," inner)
  where name s = do { n <- T.stripPrefix "\"" s >>= T.stripSuffix "\""; if isHex 64 n then Just n else Nothing }

-- | An instant as a sentence shows it: @2026-10-01T08:00:00@.
clock :: Time -> Text
clock t = case T.pack . pad <$> civil t of
  y : mo : d : h : mi : sec : us -> T.concat ([y, "-", mo, "-", d, "T", h, ":", mi, ":", sec] ++ ["." <> T.justifyRight 6 '0' u | u <- us])
  _ -> ""
  where pad n = replicate (2 - length (show n)) '0' ++ show n
