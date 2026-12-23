-- | SPEC §5: what a policy says about an event.
--
-- A schema names the events that a policy is asked about. An event that it
-- does not ask about binds, whoever wrote it.
module Standing (Policy, everything, reference) where

import Data.Text (Text)

-- | Whether the policy confirms what an actor wrote.
type Policy = Text -> Bool

-- | The policy that confirms everyone.
everything :: Policy
everything = const True

-- | The reference policy: it confirms each actor that is not on the list.
reference :: [Text] -> Policy
reference untrusted = (`notElem` untrusted)
