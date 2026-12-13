//! Generators of the entries of a todo (SPEC §4, `EntryRevised`): a revision
//! of one of a few entries, in either state, with words that need escaping.

use prodrome::event::{
    mk_entry_revised, EntryKind, EntryRevised, EntryState, Hash, TodoEvent, Word,
};
use prodrome::literal::Datetime;
use prodrome::reference::Todo;
use proptest::prelude::*;

use super::{ok, TODOS};

/// How many entries a draw can revise. A few ids make two writes revise the
/// same entry often.
pub const ENTRY_IDS: usize = 3;

/// The id of the entry with the number `number`.
pub fn entry_id(number: usize) -> Hash {
    Hash::of_bytes(&[u8::try_from(number).expect("a small number")])
}

/// A revision at `at` of an entry of `todo`, which the number `text` fixes:
/// the entry, its kind, its state and its words. Two numbers that agree
/// modulo `ENTRY_IDS` revise one entry.
pub fn revised(todo: &str, at: Datetime, actor: &str, text: u32, note: &str) -> EntryRevised {
    let text = usize::try_from(text).expect("a small number");
    let kind = EntryKind::ALL[text / ENTRY_IDS % EntryKind::ALL.len()];
    let state = EntryState::ALL[text / 2 % EntryState::ALL.len()];
    ok(mk_entry_revised(
        todo,
        at,
        actor,
        entry_id(text % ENTRY_IDS),
        kind.as_str(),
        &format!("entry {text} \\@x"),
        state.as_str(),
        note,
    ))
}

/// The event of [`revised`].
pub fn revision(todo: &str, at: Datetime, actor: &str, text: u32, note: &str) -> TodoEvent<Todo> {
    TodoEvent::EntryRevised(revised(todo, at, actor, text, note))
}

/// Words that a markup source holds: any text with a visible character.
fn words() -> impl Strategy<Value = String> {
    "\\PC{1,16}".prop_filter("a visible character", |words| !words.trim().is_empty())
}

/// A revision of an entry of one of the generator's todos, with any kind, any
/// state, any words and any note.
pub fn a_revision() -> impl Strategy<Value = EntryRevised> {
    (
        prop::sample::select(TODOS.to_vec()),
        0..ENTRY_IDS,
        prop::sample::select(EntryKind::ALL.to_vec()),
        words(),
        prop::sample::select(EntryState::ALL.to_vec()),
        "\\PC{0,8}",
    )
        .prop_map(|(todo, entry, kind, words, state, note)| {
            ok(mk_entry_revised(
                todo,
                Datetime::new(2026, 9, 1, 12, 0, 0, 0).expect("a real instant"),
                "ada",
                entry_id(entry),
                kind.as_str(),
                &words,
                state.as_str(),
                &note,
            ))
        })
}
