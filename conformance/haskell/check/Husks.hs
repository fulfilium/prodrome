-- | @husk.py@: how a keeper reads the bytes under a name (SPEC §3).
module Husks (huskFile) where

import Data.Text (Text)

import Form
import Husk
import Literal
import Todo (todos)
import Fold (Schema (events))
import Vector

huskFile :: Literal -> Check
huskFile file = check "husk.py" (row "Husks" (get "cases" (listOf huskCase)) file) concat

huskCase :: Literal -> Either Why Check
huskCase = row "HuskCase" $ do
  why <- get "why" str
  name <- get "name" str
  source <- get "print" str
  forLetters <- get "letter" str
  forTodos <- get "todo" str
  pure $ expect (why <> ": letter") forLetters (answer (kept (letter AsWritten) (Just (Husking (letter AsHusk) "Dropped")) name source))
    ++ expect (why <> ": todo") forTodos (answer (kept (events todos) (Nothing :: Maybe (Husking Letter)) name source))

answer :: Kept whole husk -> Text
answer = \case { Whole _ _ -> "whole"; Husk _ _ -> "husk"; Tampered -> "tampered"; Unparsed _ -> "unparsed" }

-- | The letter schema of the file, which has parts that are sealed.
data Letter
  = Wrote { of_ :: Text, at :: Time, actor :: Text, body :: [Part] }
  | Titled { of_ :: Text, at :: Time, actor :: Text, title :: Text }
  deriving (Eq, Show)

data Part = Boxed { key, box :: Text } | Dropped { key :: Text } | Clear { words_ :: Text }
  deriving (Eq, Show)

data Kind = AsWritten | AsHusk

-- | A letter as it was written, or as a husk: its sealed parts are boxes in the
-- one and dropped in the other.
letter :: Kind -> Form Letter
letter how = variants
  [ ("Wrote", Wrote <$> field "letter" text of_ <*> field "at" instant at <*> field "actor" text actor <*> field "body" (tupleOf part) body)
  , ("Titled", Titled <$> field "letter" text of_ <*> field "at" instant at <*> field "actor" text actor <*> field "title" text title) ]
  where
    part = variants [case how of { AsWritten -> sealed; AsHusk -> gone }, ("Clear", Clear <$> field "text" text words_)]
    sealed = ("Boxed", Boxed <$> field "key" text key <*> field "box" text box)
    gone = ("Dropped", Dropped <$> field "key" text key)
