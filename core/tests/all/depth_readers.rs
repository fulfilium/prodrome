//! Law 120 (SPEC §7.2, "Depth"), through the readers of a store: a chain of
//! references beyond the bound makes the rows near its head not link, with
//! the finding of a term too deep, and no reader of the rows overflows a
//! stack of one MiB on it. The walk over references (`lacks`, `loop_path`)
//! keeps its own stack, so a ring of 3,000 todos, every row on one loop,
//! reads on one MiB too.

use std::collections::BTreeMap;
use std::thread;

use prodrome::dag::Dag;
use prodrome::event::{mk_sealed, seal_hash, Hash, TodoEvent};
use prodrome::fpl::{
    self, mk_absent, mk_after, mk_flat, mk_least, mk_ref, mk_ref_in, mk_shift, Env, Member,
    Nesting, Node, Outcome, Prodrome, Standing, Stores,
};
use prodrome::literal::Datetime;
use prodrome::policy::Everything;
use prodrome::reference::{mk_authored, Todo};
use prodrome::registers;
use prodrome::term::{Term, DEPTH};
use prodrome::view;

type Event = TodoEvent<Todo>;

/// `f` on a thread with a stack of one MiB.
fn on_one_mib<T: Send>(f: impl FnOnce() -> T + Send) -> T {
    thread::scope(|scope| {
        thread::Builder::new()
            .stack_size(1 << 20)
            .spawn_scoped(scope, f)
            .expect("a thread")
            .join()
            .unwrap_or_else(|_| panic!("the reader panicked on a stack of one MiB"))
    })
}

fn flat() -> Term {
    mk_flat(0.5).expect("0.5 is a unit")
}

fn reference(key: String) -> Term {
    mk_ref(key).expect("a todo id")
}

/// A legacy chain of objects with one `authored` event for each todo of
/// `specs`, in order.
fn objects(specs: &[(String, Term)]) -> Vec<registers::Node<Event>> {
    let at = Datetime::new(2026, 8, 1, 0, 0, 0, 0).expect("an instant");
    let mut prev = None;
    let mut sealed = Vec::new();
    for (key, spec) in specs {
        let event = mk_authored(
            key,
            at,
            "ada",
            "todo",
            at,
            "body",
            Some(spec.clone()),
            vec![],
            "",
            "",
            "",
            None,
            vec![],
            vec![],
            "",
        )
        .expect("an event");
        let envelope = mk_sealed(prev, event);
        let hash = seal_hash(&envelope);
        prev = Some(hash.clone());
        sealed.push((hash, envelope));
    }
    sealed
        .into_iter()
        .collect::<Dag<Event>>()
        .nodes()
        .expect("a chain")
}

/// The todos `t0` to `t(n-1)` of a chain: each is the least of a flat and
/// the next, and the last a flat. So the link of `t(i)` has depth
/// `n - 1 - i`.
fn chain(n: usize) -> Vec<(String, Term)> {
    (0..n)
        .map(|i| {
            let spec = if i + 1 == n {
                flat()
            } else {
                mk_least(vec![flat(), reference(format!("t{}", i + 1))]).expect("a least")
            };
            (format!("t{i}"), spec)
        })
        .collect()
}

fn at() -> Datetime {
    Datetime::new(2026, 9, 1, 0, 0, 0, 0).expect("an instant")
}

/// Law 120: `view::entries` of a chain of 3,000 todos, on a stack of one
/// MiB, reads 0.5 for each row whose link is within the bound, and gives
/// each other row a link that does not link, with the finding of a term too
/// deep and nothing else, which the row prints as one sentence.
#[test]
fn the_rows_of_a_chain_beyond_the_bound_read_on_one_mib() {
    let n = 3_000;
    let nodes = objects(&chain(n));
    on_one_mib(|| {
        let entries = view::entries(&nodes, &fpl::Library::new(), at(), &Everything).expect("rows");
        assert_eq!(entries.len(), n);
        for entry in &entries {
            let i: usize = entry.key.as_str()[1..].parse().expect("a number");
            match entry.value() {
                Ok(value) => {
                    assert!(n - 1 - i <= DEPTH, "t{i}");
                    assert_eq!(value, Some(0.5));
                }
                Err(unlinked) => {
                    assert!(n - 1 - i > DEPTH, "t{i}");
                    assert_eq!(unlinked.nodes.nesting, Nesting::TooDeep);
                    assert!(unlinked.nodes.nodes.is_empty() && unlinked.nodes.calls.is_empty());
                    assert_eq!(
                        unlinked.to_string(),
                        format!("the linked term nests deeper than {DEPTH} levels")
                    );
                }
            }
        }
    });
}

/// Law 120: a ring of 3,000 todos, each the reference to the next: every
/// row is on one loop, and `view::entries` gives each its path, of 3,000
/// steps, on a stack of one MiB. The walk of `loop_path` keeps its own
/// stack. `lacks` of the head walks the ring too, and finds no lack.
#[test]
fn the_rows_of_a_long_ring_read_their_loops_on_one_mib() {
    let n = 3_000;
    let specs: Vec<(String, Term)> = (0..n)
        .map(|i| (format!("t{i}"), reference(format!("t{}", (i + 1) % n))))
        .collect();
    let nodes = objects(&specs);
    let stores = Stores::new().with(
        Prodrome::Legacy,
        Member {
            specs: specs.iter().cloned().collect(),
            env: Env::new(),
        },
    );
    on_one_mib(|| {
        let entries = view::entries(&nodes, &fpl::Library::new(), at(), &Everything).expect("rows");
        assert_eq!(entries.len(), n);
        for entry in &entries {
            let path = entry.loop_path().expect("every row is on the loop");
            assert_eq!(path.steps.len(), n);
        }
        let lacked = fpl::lacks(&stores, &Node::new(Prodrome::Legacy, "t0"), fpl::FIRST);
        assert!(lacked.is_empty());
    });
}

/// Law 120: a row that lacks a node and reads a chain too deep does not
/// link with both findings, joined, and prints both, the depth last after a
/// separator.
#[test]
fn a_row_that_lacks_a_node_and_reads_too_deep_prints_both() {
    let mut specs = chain(DEPTH + 5);
    specs.push((
        "y".to_owned(),
        mk_least(vec![
            reference("missing".to_owned()),
            reference("t0".to_owned()),
        ])
        .expect("a least"),
    ));
    let nodes = objects(&specs);
    on_one_mib(|| {
        let entries = view::entries(&nodes, &fpl::Library::new(), at(), &Everything).expect("rows");
        let y = entries
            .iter()
            .find(|entry| entry.key.as_str() == "y")
            .expect("the row y");
        let unlinked = y.unlinked().expect("y does not link");
        assert_eq!(unlinked.nodes.nesting, Nesting::TooDeep);
        assert_eq!(
            unlinked.nodes.nodes,
            [Node::new(Prodrome::Legacy, "missing")].into()
        );
        assert_eq!(
            unlinked.to_string(),
            format!(
                "Ref(\"missing\") names no known todo; \
                 the linked term nests deeper than {DEPTH} levels"
            )
        );
    });
}

/// Law 120: the chain compiler can make a term one level deeper for an
/// `After` with two candidates, and the link keeps the bound on the term
/// that it compiles in a member. The node `x` of a member is an `After` of
/// a conflict over 191 shifts, at the bound; linked at home it is not
/// compiled and links, and read through a `RefIn` from another member it is
/// compiled, one level deeper, and does not link.
#[test]
fn a_conflict_compiled_in_a_member_keeps_the_bound() {
    let instant =
        |day| fpl::instant_of(Datetime::new(2026, 9, day, 0, 0, 0, 0).expect("an instant"));
    let shifts = (0..DEPTH - 1).fold(flat(), |inner, _| {
        mk_shift(chrono::Duration::hours(1), inner).expect("a shift")
    });
    let x = mk_after("e".to_owned(), instant(1), shifts, mk_absent(), None).expect("an after");
    assert_eq!(x.depth(), DEPTH);
    let mut env = Env::new();
    env.outcomes.insert(
        "e".to_owned(),
        [
            Some(Outcome::Completed(instant(2))),
            Some(Outcome::Completed(instant(3))),
        ]
        .into(),
    );
    let genesis = Hash::new("ab".repeat(32)).expect("a genesis");
    let reader = mk_ref_in(genesis.as_str().to_owned(), "x".to_owned()).expect("a ref in");
    let stores = Stores::new()
        .with(
            Prodrome::Genesis(genesis.clone()),
            Member {
                specs: BTreeMap::from([("x".to_owned(), x)]),
                env,
            },
        )
        .with(
            Prodrome::Legacy,
            Member {
                specs: BTreeMap::from([("r".to_owned(), reader)]),
                env: Env::new(),
            },
        );
    let later = instant(4);
    on_one_mib(|| {
        let home = fpl::link(&Node::new(Prodrome::Genesis(genesis), "x"), &stores);
        assert!(matches!(home.at(later), Standing::Term(term) if term.depth() == DEPTH));
        let read = fpl::link(&Node::new(Prodrome::Legacy, "r"), &stores);
        assert!(matches!(
            read.at(later),
            Standing::Unknown(unknown) if unknown.nesting == Nesting::TooDeep
        ));
    });
}
