-- | @declared_term.py@: events of a declared schema that hold terms.
module Declareds (declaredTerms) where

import Declared
import Fold
import Form
import Literal
import Object
import Vector

declaredTerms :: Literal -> Check
declaredTerms file = check "declared_term.py" (row "DeclaredTerms" cases file) concat
  where
    cases = do
      s <- get "schema" (\x -> str x >>= admit)
      g <- get "genesis" str
      get "cases" (listOf (oneCase (declared s) (sha256 g)))
    oneCase s g = row "DeclaredCase" $ do
      why <- get "why" str
      source <- get "event" str
      canonical' <- get "canonical" (optional str)
      print' <- get "object" (optional str)
      name <- get "name" (optional str)
      refusal <- get "says" (optional str)
      let got = parsed (events s) source >>= \e -> (,) e <$> admitted (Change g [] e)
      pure $ case (canonical', got) of
        (Nothing, Left why') -> maybe (holds why True) (\r -> expect why r why') refusal
        (Nothing, Right _) -> holds (why <> ": is refused") False
        (Just _, _) -> check why got $ \(e, o) ->
          expect "canonical, object, name" (canonical', print', name) (Just (printed (events s) e), Just (printed object o), Just (nameOf o))
