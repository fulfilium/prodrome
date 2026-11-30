//! A `Real()` field of a declared schema (SPEC §6, law 105), law-tested over
//! generated floats.

use prodrome::declared::{Datum, Declaration, Declared, Real};
use prodrome::event::{canonical, parse_event};
use prodrome::fold::Order;
use prodrome::fpl::print_term;
use prodrome::literal::{print_literal, Finite, Value};
use prodrome::term::Term;
use proptest::prelude::*;

use crate::common::calls::a_written_term;

/// A schema with one real field, `level`, read by a total order, and a term
/// field, `aim`, so that law 105 holds over a schema with a term field: each
/// law draws the term (law 125).
pub(crate) const LEVELS: &str = "Schema(key='probe', events=(Event(name='Measured', fields=(\
Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='level', type=Real()), \
Field(name='aim', type=Term()))),), \
registers=(Register(name='level', order=Total(), inflationary=False, \
writes=(Write(event='Measured', field='level'),)),))";

fn levels() -> Declaration {
    Declaration::admit(LEVELS).expect("the schema of levels is lawful")
}

/// The event `Measured` with `level` written as `literal`, and the term
/// `aim`.
fn measured(literal: &str, aim: &Term) -> String {
    format!(
        "Measured(probe='p', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', level={literal}, \
         aim={})",
        print_term(aim)
    )
}

/// The print of a term's number `x` (SPEC §2): the one spelling of a float.
fn printed(x: f64) -> String {
    print_literal(&Value::Float(Finite::new(x).expect("a finite float")))
}

fn level(event: &Declared) -> Real {
    match event.data() {
        [_, _, _, Datum::Real(real), Datum::Term(_)] => *real,
        other => panic!("Measured holds one real, got {other:?}"),
    }
}

/// Any finite float, from every bit pattern that is finite.
fn a_finite() -> impl Strategy<Value = f64> {
    any::<u64>()
        .prop_map(f64::from_bits)
        .prop_filter("a finite float", |x| x.is_finite())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(512))]

    /// Law 105: for every finite value other than `-0.0`, the print of a
    /// real field is the print of a term's number, and the parse of that
    /// print gives the same bits. `-0.0` is the real `0.0`, which prints
    /// `0.0`.
    #[test]
    fn a_real_prints_and_parses_back_to_its_bits(x in a_finite(), aim in a_written_term()) {
        let schema = levels();
        let real = Real::new(x).expect("finite");
        let expected = if x == 0.0 { 0.0 } else { x };
        prop_assert_eq!(real.get().to_bits(), expected.to_bits());
        let event = parse_event::<Declared>(&schema, &measured(&printed(real.get()), &aim))
            .expect("a canonical real parses");
        prop_assert_eq!(level(&event).get().to_bits(), expected.to_bits());
        prop_assert_eq!(canonical(&event), measured(&printed(expected), &aim));
        let again = parse_event::<Declared>(&schema, &canonical(&event)).expect("parses");
        prop_assert_eq!(again, event);
    }

    /// Law 105: a literal that is not the print of a real is refused at the
    /// parse: an integer literal, `-0.0`, and a float that is not finite.
    #[test]
    fn a_literal_that_is_no_real_is_refused(n in any::<i64>(), aim in a_written_term()) {
        let schema = levels();
        let parse = |literal: &str| parse_event::<Declared>(&schema, &measured(literal, &aim));
        prop_assert!(parse(&n.to_string()).is_err(), "the integer {}", n);
        prop_assert!(parse("-0.0").is_err());
        let huge = format!("{}e999", n.unsigned_abs() % 1000 + 1);
        prop_assert!(parse(&huge).is_err(), "{}", huge);
        prop_assert!(parse(&format!("-{huge}")).is_err(), "-{}", huge);
    }

    /// Law 105: `Total()` over reals is the order of the numbers, and it is a
    /// partial order; two reals are equal under it exactly when they print
    /// alike.
    #[test]
    fn total_over_reals_is_the_order_of_the_numbers(
        values in prop::collection::vec(a_finite(), 1..6),
    ) {
        let schema = levels();
        let slot = schema.register("level").expect("a register");
        let data: Vec<Datum> = values
            .iter()
            .map(|x| Datum::Real(Real::new(*x).expect("finite")))
            .collect();
        let le = |a: &Datum, b: &Datum| schema.value(slot, a).le(&schema.value(slot, b));
        for (a, x) in data.iter().zip(&values) {
            prop_assert!(le(a, a));
            for (b, y) in data.iter().zip(&values) {
                prop_assert_eq!(le(a, b), x <= y, "{} ≤ {}", x, y);
                if le(a, b) && le(b, a) {
                    prop_assert_eq!(a, b);
                    prop_assert_eq!(printed(*x + 0.0), printed(*y + 0.0));
                }
                for c in &data {
                    if le(a, b) && le(b, c) {
                        prop_assert!(le(a, c));
                    }
                }
            }
        }
    }
}
