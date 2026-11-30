//! A total order with a declared least value, `Total(least=…)` (SPEC §6,
//! law 106), law-tested over generated least values and scripts of writes
//! by two replicas.

use prodrome::declared::{Datum, Declaration, Declared, Law};
use prodrome::event::{canonical_envelope, parse_event, seal_hash, Envelope};
use prodrome::fold::{read, Product};
use prodrome::fpl::print_term;
use prodrome::genesis::mk_genesis;
use prodrome::literal::{print_literal, Finite, Value};
use prodrome::policy::Everything;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::Term;
use proptest::prelude::*;

use crate::common::calls::a_written_term;

/// The type of the count: an integer, or a real in steps of a quarter.
#[derive(Debug, Clone, Copy)]
enum Kind {
    Integer,
    Real,
}

impl Kind {
    fn ty(self) -> &'static str {
        match self {
            Kind::Integer => "Integer()",
            Kind::Real => "Real()",
        }
    }

    /// The number of `step`.
    fn number(self, step: i64) -> f64 {
        match self {
            Kind::Integer => step as f64,
            Kind::Real => step as f64 / 4.0,
        }
    }

    /// The literal of `step`, in its canonical print.
    fn literal(self, step: i64) -> String {
        match self {
            Kind::Integer => print_literal(&Value::int(step)),
            Kind::Real => print_literal(&Value::Float(
                Finite::new(self.number(step)).expect("a quarter of a small integer is finite"),
            )),
        }
    }
}

/// A schema with one event, `Counted`, whose field `count` writes the
/// register `count` under `order`. Its term field `aim` writes no register,
/// so that law 106 holds over a schema with a term field: each law draws
/// the term (law 124).
fn counts(kind: Kind, order: &str, inflationary: bool) -> String {
    let inflationary = if inflationary { "True" } else { "False" };
    format!(
        "Schema(key='tally', events=(Event(name='Counted', fields=(\
         Field(name='tally', type=Text()), Field(name='at', type=Instant()), \
         Field(name='actor', type=Text()), Field(name='count', type={}), \
         Field(name='aim', type=Term()))),), \
         registers=(Register(name='count', order={order}, inflationary={inflationary}, \
         writes=(Write(event='Counted', field='count'),)),))",
        kind.ty()
    )
}

/// The event that `actor` writes at the minute `minute`, with the count
/// `literal` and the term `aim`.
fn counted(
    schema: &Declaration,
    actor: &str,
    minute: usize,
    literal: &str,
    aim: &Term,
) -> Option<Declared> {
    parse_event::<Declared>(
        schema,
        &format!(
            "Counted(tally='t', at=datetime(2026, 10, 1, {}, {}, 0), actor='{actor}', \
             count={literal}, aim={})",
            minute / 60,
            minute % 60,
            print_term(aim)
        ),
    )
    .ok()
}

fn number(datum: &Datum) -> f64 {
    match datum {
        Datum::Integer(int) => *int as f64,
        Datum::Real(real) => real.get(),
        other => panic!("a count is a number, got {other:?}"),
    }
}

/// The values that the register `count` of the tally reads, as numbers.
fn reading(schema: &Declaration, store: &MemoryStore<Declared>) -> Vec<f64> {
    let slot = schema.register("count").expect("a register");
    let held = store.held().expect("holds");
    let Some((_, stream)) = held.folded.entities().next() else {
        return Vec::new();
    };
    read(stream, None, &Everything)
        .reading(slot)
        .into_iter()
        .filter_map(|stamp| stamp.event.written(slot))
        .map(number)
        .collect()
}

/// A store in memory that holds one genesis.
fn begun(schema: &Declaration) -> MemoryStore<Declared> {
    let genesis: Envelope<Declared> =
        Envelope::Genesis(mk_genesis("tallies", &"ab".repeat(16)).expect("a genesis"));
    let print = canonical_envelope(&genesis).into_bytes();
    let store = MemoryStore::at(schema.clone());
    store
        .receive(
            [seal_hash(&genesis)].into(),
            &|_| Some(print.clone()),
            Sender::Stranger,
        )
        .expect("begins");
    store
}

fn a_kind() -> impl Strategy<Value = Kind> {
    prop_oneof![Just(Kind::Integer), Just(Kind::Real)]
}

/// A step of a script: the replica `.0` writes the count `least + .1` with
/// the term `.2`, or, with `None`, receives what the other replica holds.
fn a_script() -> impl Strategy<Value = Vec<(usize, Option<i64>, Term)>> {
    prop::collection::vec(
        (
            0usize..2,
            prop::option::weighted(0.75, -2i64..6),
            a_written_term(),
        ),
        0..16,
    )
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 106: `Total(least=b)` admits an inflationary register, and its
    /// canonical text holds the least value in its canonical print;
    /// `Total()` still refuses one, under the bottom law, with a message
    /// that names `least`; and a least value of the wrong kind is refused
    /// under the typing law.
    #[test]
    fn an_inflationary_total_needs_a_least_value(kind in a_kind(), least in -8i64..8) {
        let order = format!("Total(least={})", kind.literal(least));
        let text = counts(kind, &order, true);
        let schema = Declaration::admit(&text);
        prop_assert!(schema.is_ok(), "{:?}\n{}", schema, text);
        let schema = schema.expect("admitted");
        let slot = schema.register("count").expect("a register");
        prop_assert!(schema.inflationary(slot));
        let least_datum = schema.least(slot).expect("a declared least value");
        prop_assert_eq!(number(least_datum), kind.number(least));

        let refused = Declaration::admit(&counts(kind, "Total()", true)).unwrap_err();
        prop_assert_eq!(refused.law, Law::Bottom);
        prop_assert!(refused.detail.contains("least"), "{}", refused);

        let other = match kind {
            Kind::Integer => Kind::Real,
            Kind::Real => Kind::Integer,
        };
        let mismatched = counts(kind, &format!("Total(least={})", other.literal(least)), true);
        prop_assert_eq!(Declaration::admit(&mismatched).unwrap_err().law, Law::Typed);
    }

    /// Law 106: an inflationary register over `Total(least=b)` reads `b`
    /// before any write, and never reads lower after one, over every script
    /// of writes and receipts by two replicas. A write below `b` does not
    /// parse; a write below the replica's reading is refused by the append;
    /// every other write is taken. Once the replicas have synced, both read
    /// the greatest value that was written. After each step, each replica's
    /// fold keeps what an append reads (law 123).
    #[test]
    fn an_inflationary_count_never_reads_below_its_least(
        kind in a_kind(),
        least in -4i64..4,
        script in a_script(),
    ) {
        let text = counts(kind, &format!("Total(least={})", kind.literal(least)), true);
        let schema = Declaration::admit(&text).expect("admitted");
        let slot = schema.register("count").expect("a register");
        let b = kind.number(least);
        prop_assert_eq!(schema.least(slot).map(number), Some(b));
        let replicas = [begun(&schema), MemoryStore::at(schema.clone())];
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        // Before any write, each replica reads the least value: no write,
        // whose reading the least value stands for.
        let mut read_before: [f64; 2] = [b, b];
        let mut greatest = b;
        for (minute, (at, step, aim)) in script.into_iter().enumerate() {
            match step {
                Some(offset) => {
                    let actor = ["ada", "bo"][at];
                    let n = kind.number(least + offset);
                    let event = counted(&schema, actor, minute, &kind.literal(least + offset), &aim);
                    let Some(event) = event else {
                        prop_assert!(n < b, "{} parses, at or above {}", n, b);
                        continue;
                    };
                    prop_assert!(n >= b, "{} is below {} and parses", n, b);
                    let taken = replicas[at].append(event).is_ok();
                    prop_assert_eq!(taken, n >= read_before[at], "{} over {}", n, read_before[at]);
                    if taken {
                        greatest = greatest.max(n);
                    }
                }
                None => {
                    sync(&replicas[1 - at], &replicas[at], Sender::Stranger).expect("syncs");
                }
            }
            // Law 123 for the declared schema, whose product learns its
            // inflationary registers from a write: each replica's fold keeps
            // what an append reads.
            for replica in &replicas {
                let held = replica.held().expect("reads");
                let fresh = prodrome::laws::basis::fresh(&held.folded);
                prop_assert!(fresh.is_ok(), "{:?}", fresh);
            }
            let now = reading(&schema, &replicas[at]);
            let top = now.iter().copied().fold(b, f64::max);
            prop_assert!(now.iter().all(|value| *value >= b), "{:?} below {}", now, b);
            prop_assert!(top >= read_before[at], "{} fell below {}", top, read_before[at]);
            read_before[at] = top;
        }
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        sync(&replicas[1], &replicas[0], Sender::Stranger).expect("syncs");
        for replica in &replicas {
            let now = reading(&schema, replica);
            prop_assert!(now.iter().all(|value| *value == greatest), "{:?} {}", now, greatest);
        }
    }

    /// Law 106: two writers who write `x` and `y` concurrently, each at or
    /// above the least value, read `max(x, y)` once they have synced.
    #[test]
    fn two_writers_read_the_greater(
        kind in a_kind(),
        least in -4i64..4,
        x in 0i64..6,
        y in 0i64..6,
        aims in [a_written_term(), a_written_term()],
    ) {
        let text = counts(kind, &format!("Total(least={})", kind.literal(least)), true);
        let schema = Declaration::admit(&text).expect("admitted");
        let replicas = [begun(&schema), MemoryStore::at(schema.clone())];
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        for ((replica, (actor, step)), aim) in
            replicas.iter().zip([("ada", x), ("bo", y)]).zip(&aims)
        {
            let event = counted(&schema, actor, 1, &kind.literal(least + step), aim)
                .expect("at or above the least value");
            replica.append(event).expect("the first write climbs from the least value");
        }
        sync(&replicas[0], &replicas[1], Sender::Stranger).expect("syncs");
        sync(&replicas[1], &replicas[0], Sender::Stranger).expect("syncs");
        let greater = kind.number(least + x.max(y));
        for replica in &replicas {
            let now = reading(&schema, replica);
            prop_assert!(!now.is_empty());
            prop_assert!(now.iter().all(|value| *value == greater), "{:?} {}", now, greater);
        }
    }

    /// Law 106: under `Total(least=b)` a register that is not inflationary
    /// also refuses a write below `b`, at the parse, with a message that
    /// names the least value; a write at or above `b` parses.
    #[test]
    fn a_write_below_the_least_value_is_refused(
        kind in a_kind(),
        least in -4i64..4,
        offset in -4i64..4,
        aim in a_written_term(),
    ) {
        let text = counts(kind, &format!("Total(least={})", kind.literal(least)), false);
        let schema = Declaration::admit(&text).expect("admitted");
        let literal = kind.literal(least + offset);
        let event = parse_event::<Declared>(
            &schema,
            &format!(
                "Counted(tally='t', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', \
                 count={literal}, aim={})",
                print_term(&aim)
            ),
        );
        if offset < 0 {
            let refusal = event.unwrap_err().to_string();
            prop_assert!(refusal.contains(&kind.literal(least)), "{}", refusal);
        } else {
            prop_assert!(event.is_ok(), "{:?}", event);
        }
    }
}
