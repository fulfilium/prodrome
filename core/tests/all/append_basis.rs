//! Law 122: an append reads what the fold keeps for its entity, and answers
//! what the scan of the entity's whole stream answers (SPEC §3, "Appending
//! writes a `Change`").
//!
//! The script machine (law 68) checks the law at every append of every
//! script: before each append, its judge (`core/src/laws/script/judge.rs`)
//! reads the writer's whole stream of the entity, as the append did before
//! the fold kept what an append reads. The judge answers the first twin, the
//! store's refusal of a mistyped reference, the refusal of the product of
//! every write, or the name of the change on the writes that no other write
//! descends from. The store must answer the same name, or refuse in the same
//! words.
//!
//! The scripts here are longer than those of law 68, so that an entity
//! receives many writes from three writers who append, receive in part and
//! sync, with twins and faults among the writes. They run over the schemas
//! that have an inflationary register, because only those refuse: the
//! composed schema `Both<Mark, Peak>`, with a discrete side and an
//! inflationary side; the floored review, which refuses a merge that does
//! not stand on a review, a rule beyond its order; and the proposal, whose
//! writes can write two inflationary registers at once. The todo schema's
//! scripts check the law under law 68 (`script.rs`).

use prodrome::laws::script::{self, a_script, Who};
use prodrome::policy::Untrusted;
use proptest::prelude::*;

use crate::both::a_pair_write;
use crate::both::sides::pair;
use crate::climb::a_proposal_write;
use crate::declared::proposal::ProposalVocabulary;
use crate::floored::a_floored_write;
use crate::schema_laws::failed;

/// The longest script drawn: twice the length of law 68's.
const STEPS: usize = 80;

proptest! {
    #![proptest_config(crate::common::cases::cases(64))]

    /// Law 122 over the composed schema `Both<Mark, Peak>`: each append
    /// answers the name that the scan of its entity's stream gives, or
    /// refuses in the same words.
    #[test]
    fn a_composed_append_answers_what_the_scan_answers(
        script in a_script(a_pair_write, STEPS),
    ) {
        script::run(&pair(), &script).map_err(failed)?;
    }

    /// Law 122 over the floored review, whose refusal holds a rule that its
    /// order does not state.
    #[test]
    fn a_floored_append_answers_what_the_scan_answers(
        script in a_script(a_floored_write, STEPS),
    ) {
        script::run(&Default::default(), &script).map_err(failed)?;
    }

    /// Law 122 over the proposal, under a host's policy where `ben` does not
    /// bind: the append reads every write that the writer holds, whoever
    /// wrote it, so the policy changes no answer.
    #[test]
    fn a_proposal_append_answers_what_the_scan_answers(
        script in a_script(a_proposal_write, STEPS),
    ) {
        let policy = Untrusted::of([Who::Ben.actor()]);
        script::run_with(&ProposalVocabulary, &script, &policy, |_, _| Ok(()))
            .map_err(failed)?;
    }
}
