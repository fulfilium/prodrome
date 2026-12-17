//! A store writes only an object that a reader parses back (SPEC §3, law
//! 126): an append refuses an event whose object would nest deeper than the
//! parser reads, at the todo schema as at a declared schema
//! (`declared_term.rs`).

use std::sync::atomic::{AtomicUsize, Ordering};

use prodrome::event::{
    canonical_envelope, mk_spec_revised, parse_envelope, seal_hash, Envelope, TodoEvent,
};
use prodrome::fpl::{self, mk_flat, mk_offset};
use prodrome::genesis::mk_genesis;
use prodrome::literal::{Datetime, MAX_DEPTH};
use prodrome::policy::Everything;
use prodrome::reference::Todo;
use prodrome::store::{EventStore, MemoryStore, Replica, Sender};
use prodrome::term::Term;
use prodrome::todo::TodoVocabulary;

use crate::common::terms::ok;

type Event = TodoEvent<Todo>;

/// `Offset(delta=0.0, …)` `levels` times around `Flat(value=0.5)`: a term
/// whose print nests `levels + 1` levels deep.
fn nested(levels: usize) -> Term {
    (0..levels).fold(ok(mk_flat(0.5)), |term, _| ok(mk_offset(0.0, term)))
}

/// A `SpecRevised` that a program builds with the smart constructor, with
/// no parse of a print.
fn revised(spec: Term) -> Event {
    let at = Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("an instant");
    mk_spec_revised("deep", at, "ada", spec, "").expect("a todo event")
}

/// The refusal of an object whose print nests `levels` levels.
fn refusal(levels: usize) -> String {
    format!(
        "the print of the object nests {levels} levels deep, and a reader parses an object to \
         {MAX_DEPTH} levels: write a value that nests less deep"
    )
}

/// Law 126 at `store`: a spec at `TERM_NESTING` is written and its object
/// parses back to the event; a spec one level deeper is refused, and the
/// store holds nothing more.
fn writes_only_what_it_reads(store: &impl Replica<Event>) {
    let deepest = revised(nested(fpl::TERM_NESTING - 1));
    let name = store
        .append(deepest.clone())
        .expect("the deepest spec is written");
    let print = String::from_utf8(store.print(&name).expect("held")).expect("text");
    match parse_envelope::<Event>(&TodoVocabulary::default(), &print) {
        Ok(Envelope::Change(change)) => assert_eq!(*change.event, deepest),
        other => panic!("the object parses back to the change, got {other:?}"),
    }
    let tips = store.tips().expect("tips");
    let refused = store
        .append(revised(nested(fpl::TERM_NESTING)))
        .expect_err("one level deeper is refused");
    assert_eq!(refused.to_string(), refusal(MAX_DEPTH + 1));
    assert_eq!(store.tips().expect("tips"), tips, "nothing is written");
}

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// Law 126: the store in memory and the store on disk write a todo's spec
/// that a program built, as deep as a reader parses the object back, and
/// refuse one level more with the nesting of the object.
#[test]
fn a_store_writes_only_an_object_that_a_reader_parses() {
    let genesis: Envelope<Event> =
        Envelope::Genesis(mk_genesis("deep", &"0".repeat(32)).expect("a genesis"));
    let print = canonical_envelope(&genesis).into_bytes();
    let memory = MemoryStore::<Event>::default();
    memory
        .receive(
            [seal_hash(&genesis)].into(),
            &|_| Some(print.clone()),
            Sender::Stranger,
        )
        .expect("receives its genesis");
    writes_only_what_it_reads(&memory);
    let root = std::env::temp_dir().join(format!(
        "prodrome-readable-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let disk = EventStore::<Event, Everything>::new(&root, Everything);
    disk.init("deep").expect("begins");
    writes_only_what_it_reads(&disk);
    std::fs::remove_dir_all(&root).expect("removes the store");
}
