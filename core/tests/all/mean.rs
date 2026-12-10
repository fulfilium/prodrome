//! The laws of `Mean`, the weighted power mean of the kernel (SPEC §7, laws
//! 152 and 153), over generated terms, weights and environments. The
//! vector of its stored encoding is a row of `conformance/hash.py`, which
//! `term_hash.rs` reads.

use crate::common;

use common::terms::{a_term, an_env, hours, members_of, moment, ok};
use prodrome::fpl::{self, Closed};
use prodrome::term::Term;
use proptest::prelude::*;

fn closed(term: &Term) -> Closed {
    Closed::of(term).expect("the generators build no Ref and no Call")
}

fn an_exponent() -> impl Strategy<Value = f64> {
    prop::sample::select(vec![-32.0, -8.0, -4.0, -1.0, -0.5, 0.0])
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 152: a `Mean` whose every weight is 1 reads as the `Conj` of its
    /// terms, bit for bit, at every instant and in every environment. A
    /// member that reads `∅` is left out of both.
    #[test]
    fn law_152_a_mean_with_every_weight_1_reads_as_conj(
        terms in prop::collection::vec(a_term(), 1..5),
        p in an_exponent(),
        env in an_env(),
        now in hours(),
    ) {
        let conj = closed(&ok(fpl::mk_conj(terms.clone(), p)));
        let ones = terms.into_iter().map(|term| (1.0, term)).collect();
        let mean = closed(&ok(fpl::mk_mean(members_of(ones), p)));
        let now = moment(now);
        let (mean, conj) = (fpl::fulfillment(&mean, now, &env), fpl::fulfillment(&conj, now, &env));
        prop_assert_eq!(mean.map(f64::to_bits), conj.map(f64::to_bits));
    }

    /// Law 153: scaling every weight of a `Mean` by one factor greater than
    /// 0 does not change its reading, to a relative error of 1e-12.
    #[test]
    fn law_153_scaling_every_weight_keeps_the_reading(
        members in prop::collection::vec((0.25f64..4.0, a_term()), 1..5),
        factor in 0.01f64..100.0,
        p in an_exponent(),
        env in an_env(),
        now in hours(),
    ) {
        let scaled = members
            .iter()
            .map(|(weight, term)| (weight * factor, term.clone()))
            .collect();
        let mean = closed(&ok(fpl::mk_mean(members_of(members), p)));
        let scaled = closed(&ok(fpl::mk_mean(members_of(scaled), p)));
        let now = moment(now);
        match (fpl::fulfillment(&mean, now, &env), fpl::fulfillment(&scaled, now, &env)) {
            (Some(mean), Some(scaled)) => {
                prop_assert!((mean - scaled).abs() <= 1e-12 * mean.max(1e-3), "{mean} != {scaled}");
            }
            (mean, scaled) => prop_assert_eq!(mean, scaled),
        }
    }
}

/// The smart constructor refuses a weight that is not finite and greater
/// than 0, an exponent outside `[-32, 0]`, and a `Mean` with no member.
#[test]
fn the_smart_constructor_refuses_a_weight_out_of_bounds() {
    let flat = || ok(fpl::mk_flat(0.5));
    for weight in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(fpl::mk_mean(members_of(vec![(weight, flat())]), -1.0).is_err());
    }
    for p in [0.5, -33.0, f64::NAN] {
        assert!(fpl::mk_mean(members_of(vec![(1.0, flat())]), p).is_err());
    }
    assert!(fpl::mk_mean(Vec::new(), -1.0).is_err());
    assert!(fpl::mk_mean(members_of(vec![(1e-300, flat())]), -32.0).is_ok());
}

/// A member with twice the weight counts as two members of weight 1.
#[test]
fn a_weight_of_2_counts_a_member_twice() {
    let flat = |value: f64| ok(fpl::mk_flat(value));
    let weighted = closed(&ok(fpl::mk_mean(
        members_of(vec![(2.0, flat(0.2)), (1.0, flat(0.8))]),
        -1.0,
    )));
    let twice = closed(&ok(fpl::mk_conj(
        vec![flat(0.2), flat(0.2), flat(0.8)],
        -1.0,
    )));
    let env = fpl::Env::new();
    let (weighted, twice) = (
        fpl::fulfillment(&weighted, moment(0), &env).expect("a value"),
        fpl::fulfillment(&twice, moment(0), &env).expect("a value"),
    );
    assert!((weighted - twice).abs() < 1e-15, "{weighted} != {twice}");
    assert!((weighted - 3.0 / (2.0 / 0.2 + 1.0 / 0.8)).abs() < 1e-15);
}
