//! An observation is a quantisation of `[0, 1] ∪ {∅}`: monotone on numbers,
//! onto its steps' ends, and `∅` only for `∅`.
//!
//! And law 38 (the design's law 9, `docs/design-register-types.md` §7): composed with a term, the
//! observed value is a step function of time, and `next_change` answers its
//! next step exactly on the exact fragment and never late anywhere.

use std::num::NonZeroU32;

use crate::common::horizon::a_cut;
use crate::common::terms::{
    a_closed_leaf, an_env, an_exact_term, grown_to, hours, members_of, moment, ok, Kinds, EVENTS,
};
use chrono::Duration;
use prodrome::fpl::{self, Closed, Env, Instant, Outcome};
use prodrome::observe::{
    next_change, next_change_before, observed, NextChange, Observation, Rounding,
};
use prodrome::term::{KernelF, Term};
use proptest::prelude::*;

fn an_observation() -> impl Strategy<Value = Observation> {
    (
        1u32..=1000,
        prop::sample::select(vec![Rounding::Down, Rounding::Nearest, Rounding::Up]),
    )
        .prop_map(|(levels, rounding)| {
            Observation::new(NonZeroU32::new(levels).expect("positive"), rounding)
        })
}

proptest! {
    #![proptest_config(crate::common::cases::cases(512))]

    /// A larger value is never observed as a smaller step, so each step
    /// observes an interval of values.
    #[test]
    fn an_observation_is_monotone(
        observation in an_observation(),
        a in 0.0f64..=1.0,
        b in 0.0f64..=1.0,
    ) {
        let (low, high) = if a <= b { (a, b) } else { (b, a) };
        prop_assert!(observation.observe(Some(low)) <= observation.observe(Some(high)));
    }

    /// The ends of `[0, 1]` are the first and last steps, and `∅` is observed
    /// as itself and is the only value that is.
    #[test]
    fn an_observation_keeps_its_ends_and_absence(
        observation in an_observation(),
        x in 0.0f64..=1.0,
    ) {
        prop_assert_eq!(observation.observe(Some(0.0)), Some(0));
        prop_assert_eq!(observation.observe(Some(1.0)), Some(observation.levels().get()));
        prop_assert_eq!(observation.observe(None), None);
        prop_assert!(observation.observe(Some(x)).is_some());
    }

    /// Down and up bracket the nearest, and agree exactly on the steps' ends.
    #[test]
    fn the_roundings_bracket_one_another(levels in 1u32..=1000, x in 0.0f64..=1.0) {
        let levels = NonZeroU32::new(levels).expect("positive");
        let read = |rounding| Observation::new(levels, rounding).observe(Some(x));
        prop_assert!(read(Rounding::Down) <= read(Rounding::Nearest));
        prop_assert!(read(Rounding::Nearest) <= read(Rounding::Up));
        prop_assert!(read(Rounding::Up) <= read(Rounding::Down).map(|step| step + 1));
    }
}

#[test]
fn a_percent_is_a_hundred_steps_to_the_nearest() {
    let percent = Observation::PERCENT;
    assert_eq!(percent.levels().get(), 100);
    assert_eq!(percent.rounding(), Rounding::Nearest);
    assert_eq!(percent.observe(Some(0.424)), Some(42));
    assert_eq!(percent.observe(Some(0.4251)), Some(43));
    assert_eq!(percent.observe(Some(0.999)), Some(100));
}

// --- Law 38: the observed value is a step function, and `next_change` its next step

/// A term the dense samplings below can afford: every constructor, and at
/// most one `Within` (nested windows multiply their 65 samples).
fn a_sampled_term() -> impl Strategy<Value = Term> {
    let small = || grown_to(a_closed_leaf(), 3, 16, Kinds::NoWithin);
    prop_oneof![
        3 => small(),
        1 => (1i64..72, prop::sample::select(vec![-4.0, -1.0, 0.0]), small())
            .prop_map(|(w, p, t)| ok(fpl::mk_within(Duration::hours(w), p, t))),
    ]
}

/// An instant on the hourly grid or between two of its points.
fn an_instant() -> impl Strategy<Value = Instant> {
    (hours(), prop_oneof![Just(0i64), 0i64..3_600_000_000])
        .prop_map(|(h, us)| moment(h) + Duration::microseconds(us))
}

fn closed(term: &Term) -> Closed {
    Closed::of(term).expect("the generators build no Ref")
}

fn seen(term: &Closed, at: Instant, env: &Env, observation: Observation) -> Option<u32> {
    observation.observe(fpl::fulfillment(term, at, env))
}

/// How far a check looks for a term that never changes.
fn horizon() -> Duration {
    Duration::hours(2000)
}

/// Law 38 (a) and (b): constant on `[t₀, t₁)`, read at evenly spaced instants
/// and the last microsecond before `t₁`; and on the exact fragment, different
/// at `t₁`.
fn steps(
    term: &Term,
    env: &Env,
    now: Instant,
    observation: Observation,
) -> Result<(), TestCaseError> {
    let term = closed(term);
    let here = seen(&term, now, env, observation);
    let next = next_change(&term, now, env, observation);
    prop_assert_eq!(
        next,
        next_change(&term, now, env, observation),
        "a function of its arguments"
    );
    let until = next.at.unwrap_or(now + horizon());
    prop_assert!(until > now);
    for i in 0..256 {
        let at = now + (until - now) * i / 256;
        prop_assert_eq!(
            seen(&term, at, env, observation),
            here,
            "changed at {} before {:?}",
            at,
            next
        );
    }
    prop_assert_eq!(
        seen(&term, until - Duration::microseconds(1), env, observation),
        here
    );
    if let (true, Some(at)) = (next.exact, next.at) {
        prop_assert_ne!(seen(&term, at, env, observation), here, "no step at {}", at);
    }
    Ok(())
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 38 over the exact fragment: `t₁` is the observed value's next step.
    #[test]
    fn an_exact_term_answers_its_next_step(
        term in an_exact_term(),
        now in an_instant(),
        observation in an_observation(),
    ) {
        steps(&term, &Env::new(), now, observation)?;
        let next = next_change(&closed(&term), now, &Env::new(), observation);
        prop_assert!(next.exact);
    }

    /// Law 38 over every constructor and an environment: constant up to the
    /// answer, and a step there wherever the answer says it is exact.
    #[test]
    fn every_term_is_constant_until_its_answer(
        term in a_sampled_term(),
        env in an_env(),
        now in an_instant(),
        observation in an_observation(),
    ) {
        steps(&term, &env, now, observation)?;
    }

    /// Never late: `t₁` is no later than the first change an hourly sampling
    /// finds.
    #[test]
    fn the_answer_is_never_later_than_a_sampled_change(
        term in a_sampled_term(),
        env in an_env(),
        now in an_instant(),
        observation in an_observation(),
    ) {
        let term = closed(&term);
        let here = seen(&term, now, &env, observation);
        let next = next_change(&term, now, &env, observation);
        let found = (1..=horizon().num_hours())
            .map(|h| now + Duration::hours(h))
            .find(|at| seen(&term, *at, &env, observation) != here);
        if let Some(found) = found {
            prop_assert!(next.at.is_some_and(|at| at <= found), "{:?} after a change at {}", next, found);
        }
    }

    /// The observed schedule MEANS the observed value: on the exact fragment
    /// it reads as `observation ∘ ⟦term⟧` at every instant from `now`, at
    /// each of its knots and the microsecond before, and its `next_change`
    /// is `next_change`; off it there is none, and an exact answer of
    /// `next_change` is a step all the same (law 38).
    #[test]
    fn the_observed_schedule_is_the_observed_value(
        term in a_sampled_term(),
        now in an_instant(),
        observation in an_observation(),
        k in prop::collection::vec(0i64..2000 * 3600, 8),
    ) {
        let term = closed(&term);
        let env = Env::new();
        let Some(schedule) = observed(&term, now, &env, observation) else {
            let next = next_change(&term, now, &env, observation);
            if let (true, Some(at)) = (next.exact, next.at) {
                let here = seen(&term, now, &env, observation);
                prop_assert_ne!(seen(&term, at, &env, observation), here);
                let before = at - Duration::microseconds(1);
                prop_assert_eq!(seen(&term, before, &env, observation), here);
            }
            return Ok(());
        };
        prop_assert_eq!(
            next_change(&term, now, &env, observation),
            NextChange { at: schedule.next_change(now), exact: true }
        );
        let one = Duration::microseconds(1);
        let mut at: Vec<Instant> = k.iter().map(|s| now + Duration::seconds(*s)).collect();
        at.push(now);
        for (knot, _) in schedule.knots() {
            prop_assert!(*knot > now);
            at.extend([*knot - one, *knot]);
        }
        for t in at.into_iter().filter(|t| *t >= now) {
            prop_assert_eq!(*schedule.at(t), seen(&term, t, &env, observation), "at {}", t);
        }
    }

    /// No state: a step answers the same end from every instant inside it,
    /// so a client that asks again mid-step is told the same instant.
    #[test]
    fn every_instant_of_a_step_answers_its_end(
        term in an_exact_term(),
        now in an_instant(),
        observation in an_observation(),
        k in 0i32..16,
    ) {
        let term = closed(&term);
        let next = next_change(&term, now, &Env::new(), observation);
        let until = next.at.unwrap_or(now + horizon());
        let inside = now + (until - now) * k / 16;
        prop_assert_eq!(next_change(&term, inside, &Env::new(), observation).at, next.at);
    }

    /// Law 38: a member with no value is no member of a mean, so it changes
    /// no answer, on the exact fragment or off it.
    #[test]
    fn a_member_with_no_value_changes_no_next_change(
        members in prop::collection::vec(
            (0.25f64..4.0, grown_to(a_closed_leaf(), 2, 8, Kinds::NoWithin)),
            1..4,
        ),
        p in prop::sample::select(vec![-8.0, -4.0, -1.0, 0.0]),
        env in an_env(),
        now in an_instant(),
        observation in an_observation(),
    ) {
        let next = |members: &[(f64, Term)]| {
            let mean = closed(&ok(fpl::mk_mean(members_of(members.to_vec()), p)));
            next_change(&mean, now, &env, observation)
        };
        let mut and_absent = members.clone();
        and_absent.push((1.0, fpl::mk_absent()));
        prop_assert_eq!(next(&and_absent), next(&members));
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 200: a horizon changes no answer that a caller keeps with
    /// `sooner`. Terms on and off the exact fragment, horizons before, at
    /// and after the plain answer, and held answers that are exact and that
    /// are not.
    #[test]
    fn a_horizon_keeps_what_sooner_keeps(
        term in a_sampled_term(),
        env in an_env(),
        now in an_instant(),
        observation in an_observation(),
        cut in a_cut(),
    ) {
        let term = closed(&term);
        let plain = next_change(&term, now, &env, observation);
        let before = cut.before(plain, now);
        let answer = next_change_before(&term, now, &env, observation, Some(before));
        cut.agrees(plain, answer, before)?;
        prop_assert_eq!(next_change_before(&term, now, &env, observation, None), plain);
    }
}

// --- Law 229: a term cut to the instants from `now` on reads as the term

/// Each knot of each `Piecewise` of `term`, at any depth, and each anchor of a
/// layer that reads its child from the anchor on: the instants where a cut
/// can go wrong.
fn edges(term: &Closed) -> Vec<Instant> {
    term.cata(|layer: KernelF<Vec<Instant>>| {
        let own: Vec<Instant> = match &layer {
            KernelF::Piecewise(schedule) => schedule.knots().iter().map(|(at, _)| *at).collect(),
            KernelF::After { anchor, .. }
            | KernelF::Recur { anchor, .. }
            | KernelF::Periodic { anchor, .. } => vec![*anchor],
            KernelF::Flat { .. }
            | KernelF::Decay { .. }
            | KernelF::Curve { .. }
            | KernelF::Absent
            | KernelF::Conj { .. }
            | KernelF::Least { .. }
            | KernelF::Mean { .. }
            | KernelF::Offset { .. }
            | KernelF::Gate { .. }
            | KernelF::OffsetBy { .. }
            | KernelF::Shift { .. }
            | KernelF::Within { .. }
            | KernelF::Importance { .. } => Vec::new(),
        };
        layer
            .children()
            .into_iter()
            .flatten()
            .copied()
            .chain(own)
            .collect()
    })
}

/// A term with history: a `Piecewise` of several pieces, under the layers
/// that read a child at other instants than their own (`Shift` back,
/// `Within`, `Periodic`, and the `term` branch of `After` and `Recur`), and
/// under pointwise layers, up to three levels. The instants lie on a narrow
/// grid, so that a layer often reads a piece that ends before `now`.
fn a_history_term() -> impl Strategy<Value = Term> {
    let near = || -48i64..48;
    let history = (
        a_closed_leaf(),
        prop::collection::btree_set(near(), 1..5),
        prop::collection::vec(a_closed_leaf(), 4),
    )
        .prop_map(|(head, ats, pieces)| {
            ok(fpl::mk_piecewise(
                head,
                ats.into_iter()
                    .zip(pieces)
                    .map(|(at, piece)| (moment(at), piece))
                    .collect(),
            ))
        });
    history.prop_recursive(3, 12, 2, move |inner| {
        prop_oneof![
            (
                prop::sample::select(EVENTS.to_vec()),
                near(),
                inner.clone(),
                inner.clone()
            )
                .prop_map(|(e, a, t, p)| ok(fpl::mk_after(
                    e.to_string(),
                    moment(a),
                    t,
                    p,
                    None
                ))),
            (
                prop::sample::select(EVENTS.to_vec()),
                near(),
                inner.clone(),
                inner.clone()
            )
                .prop_map(|(e, a, t, p)| ok(fpl::mk_recur(
                    e.to_string(),
                    moment(a),
                    t,
                    p
                ))),
            (1i64..96, near(), inner.clone()).prop_map(|(p, a, t)| ok(fpl::mk_periodic(
                Duration::hours(p),
                moment(a),
                t
            ))),
            (-96i64..=0, inner.clone()).prop_map(|(h, t)| ok(fpl::mk_shift(Duration::hours(h), t))),
            (1i64..24, inner.clone()).prop_map(|(w, t)| ok(fpl::mk_within(
                Duration::hours(w),
                -1.0,
                t
            ))),
            prop::collection::vec(inner, 1..3).prop_map(|ts| ok(fpl::mk_least(ts))),
        ]
    })
}

/// Each of `EVENTS` completed, cancelled or tended near the instants of
/// [`a_history_term`], or as [`an_env`] draws it.
fn a_near_env() -> impl Strategy<Value = Env> {
    let near = || -48i64..48;
    prop_oneof![
        1 => an_env().boxed(),
        2 => (
            prop::collection::vec(prop::option::of((any::<bool>(), near())), 3),
            prop::collection::vec(prop::collection::btree_set(near(), 0..3), 3),
        )
            .prop_map(|(bound, tended)| {
                let mut env = Env::new();
                for ((name, bound), tendings) in EVENTS.iter().zip(bound).zip(tended) {
                    if let Some((completed, at)) = bound {
                        let outcome = if completed {
                            Outcome::Completed(moment(at))
                        } else {
                            Outcome::Cancelled(moment(at))
                        };
                        env.outcomes.insert((*name).to_string(), [Some(outcome)].into());
                    }
                    if !tendings.is_empty() {
                        env.tended.insert(
                            (*name).to_string(),
                            tendings.into_iter().map(moment).collect(),
                        );
                    }
                }
                env
            })
            .boxed(),
    ]
}

/// An instant a microsecond before, at, or a microsecond after one of
/// `edges`, or one of [`an_instant`] where `edges` is empty or the draw
/// says so.
#[derive(Debug, Clone)]
enum Near {
    Edge(prop::sample::Index, i64),
    Any(Instant),
}

fn a_near() -> impl Strategy<Value = Near> {
    prop_oneof![
        3 => (any::<prop::sample::Index>(), -1i64..=1).prop_map(|(i, us)| Near::Edge(i, us)),
        1 => an_instant().prop_map(Near::Any),
    ]
}

impl Near {
    fn at(&self, edges: &[Instant]) -> Instant {
        match self {
            Near::Edge(index, us) if !edges.is_empty() => {
                *index.get(edges) + Duration::microseconds(*us)
            }
            Near::Edge(_, _) => moment(0),
            Near::Any(at) => *at,
        }
    }
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 229: the cut of a term to the instants from `now` on reads as the
    /// term at each instant `t` from `now` on, against each environment. The
    /// cut of that cut at `t` is the cut of the term at `t`. So `observed`,
    /// `next_change` and the bound search with a horizon answer from `t` for
    /// the cut as for the term. Terms of every constructor with `Piecewise`
    /// at any depth, and `now` and `t` before, at and after each knot and
    /// anchor.
    #[test]
    fn a_term_cut_from_now_reads_as_the_term_from_now(
        term in prop_oneof![a_sampled_term(), a_history_term()],
        env in a_near_env(),
        observation in an_observation(),
        now in a_near(),
        later in prop::collection::vec(a_near(), 1..4),
        cut in a_cut(),
    ) {
        let whole = closed(&term);
        let edges = edges(&whole);
        let now = now.at(&edges);
        let onward = fpl::onward(&whole, now);
        let one = Duration::microseconds(1);
        let mut instants: Vec<Instant> = later.iter().map(|near| near.at(&edges)).collect();
        instants.push(now);
        for t in instants.into_iter().filter(|t| *t >= now) {
            for at in [t, t + one, t + Duration::hours(1)] {
                prop_assert_eq!(
                    fpl::fulfillment(&onward, at, &env),
                    fpl::fulfillment(&whole, at, &env),
                    "at {} from {}", at, now
                );
            }
            prop_assert_eq!(fpl::onward(&onward, t), fpl::onward(&whole, t), "cut at {} then {}", now, t);
            prop_assert_eq!(
                observed(&onward, t, &env, observation),
                observed(&whole, t, &env, observation)
            );
            let plain = next_change(&whole, t, &env, observation);
            prop_assert_eq!(next_change(&onward, t, &env, observation), plain);
            let before = Some(cut.before(plain, t));
            prop_assert_eq!(
                next_change_before(&onward, t, &env, observation, before),
                next_change_before(&whole, t, &env, observation, before)
            );
        }
    }
}

fn decay() -> Term {
    ok(fpl::mk_decay(
        0.9,
        0.1,
        moment(100),
        Duration::hours(100),
        None,
    ))
}

/// A `Decay` read in whole percents: 0.98 until its window opens, then 0.9
/// falling a percent every 1.25 hours, the first half-percent in 37.5
/// minutes; and `end` for ever after its date.
#[test]
fn a_decay_steps_where_its_line_crosses_a_percent() {
    let term = closed(&decay());
    let env = Env::new();
    let next = |at| next_change(&term, at, &env, Observation::PERCENT);
    assert_eq!(
        next(moment(-50)),
        NextChange {
            at: Some(moment(0)),
            exact: true
        }
    );
    let first = next(moment(0)).at.expect("a step");
    let crossing = moment(0) + Duration::seconds(37 * 60 + 30);
    assert!(
        (first - crossing)
            .num_microseconds()
            .is_some_and(|us| us.abs() <= 1),
        "{first} vs {crossing}"
    );
    assert_eq!(next(moment(100)).at, None);
    assert_eq!(next(moment(400)).at, None);
}

#[test]
fn a_flat_term_never_changes() {
    let term = closed(&ok(fpl::mk_flat(0.42)));
    let next = next_change(&term, moment(0), &Env::new(), Observation::PERCENT);
    assert_eq!(
        next,
        NextChange {
            at: None,
            exact: true
        }
    );
}

/// A schedule that starts absent changes where its first piece starts, and a
/// coarser observation sees fewer steps than a finer one.
#[test]
fn a_schedule_steps_at_its_knots_and_a_coarse_view_steps_less() {
    let schedule = ok(fpl::mk_piecewise(
        fpl::mk_absent(),
        vec![(moment(10), decay())],
    ));
    let term = closed(&schedule);
    let env = Env::new();
    assert_eq!(
        next_change(&term, moment(0), &env, Observation::PERCENT).at,
        Some(moment(10))
    );
    let tenths = Observation::new(NonZeroU32::new(10).expect("positive"), Rounding::Down);
    let fine = next_change(&term, moment(10), &env, Observation::PERCENT).at;
    let coarse = next_change(&term, moment(10), &env, tenths).at;
    assert!(fine < coarse, "{fine:?} vs {coarse:?}");
}

/// An `After` whose two readings are flat changes where its binding comes
/// into force, and never where none is held.
#[test]
fn an_after_changes_where_its_binding_comes_into_force() {
    let after = ok(fpl::mk_after(
        "alpha".into(),
        moment(0),
        ok(fpl::mk_flat(0.3)),
        ok(fpl::mk_flat(0.6)),
        None,
    ));
    let term = closed(&after);
    let mut env = Env::new();
    assert_eq!(
        next_change(&term, moment(0), &env, Observation::PERCENT),
        NextChange {
            at: None,
            exact: true
        },
        "an enclosure that proves never is the step itself"
    );
    env.bind("alpha", Outcome::Completed(moment(50)));
    assert_eq!(
        next_change(&term, moment(0), &env, Observation::PERCENT),
        NextChange {
            at: Some(moment(50)),
            exact: true
        }
    );
}

/// A binding between two microseconds: the microsecond before it still reads
/// the pending term, and the search reads it.
#[test]
fn a_binding_between_two_microseconds_hides_no_change() {
    let after = ok(fpl::mk_after(
        "alpha".into(),
        moment(0),
        ok(fpl::mk_flat(0.5)),
        ok(fpl::mk_piecewise(
            ok(fpl::mk_flat(0.5)),
            vec![(moment(50), ok(fpl::mk_flat(0.2)))],
        )),
        None,
    ));
    let mut env = Env::new();
    env.bind(
        "alpha",
        Outcome::Completed(moment(50) + Duration::nanoseconds(500)),
    );
    assert_eq!(
        next_change(&closed(&after), moment(0), &env, Observation::PERCENT),
        NextChange {
            at: Some(moment(50)),
            exact: true
        }
    );
}

/// Law 200, where the search stops for its work just past the horizon: the
/// bound is the horizon, and never later.
#[test]
fn a_bound_is_never_past_the_horizon() {
    let falling = ok(fpl::mk_decay(
        0.9,
        0.1,
        moment(100),
        Duration::hours(10),
        None,
    ));
    let mut members = vec![(1.0, ok(fpl::mk_flat(0.5))); 199];
    members.push((1.0, falling));
    let mean = ok(fpl::mk_mean(members_of(members), -4.0));
    let term = closed(&ok(fpl::mk_within(Duration::hours(3), -4.0, mean)));
    let now = moment(97);
    for us in 1..=20 {
        let before = now + Duration::microseconds(us);
        let env = Env::new();
        let next = next_change_before(&term, now, &env, Observation::PERCENT, Some(before));
        assert!(
            next.at.is_none_or(|at| at <= before),
            "{next:?} past {us}µs"
        );
    }
}

/// A composite of parts that move together is enclosed exactly by its parts'
/// ends, so the search passes it in few stretches and answers its step.
#[test]
fn a_conjunction_of_falling_parts_answers_its_step() {
    let falling = |end| {
        ok(fpl::mk_decay(
            0.9,
            0.1,
            moment(end),
            Duration::hours(100),
            None,
        ))
    };
    answers_its_steps(&closed(&ok(fpl::mk_conj(
        vec![falling(100), falling(150)],
        -4.0,
    ))));
}

/// A member with no value does not make the answer early: the next change
/// of a mean with an empty member is its next step.
#[test]
fn a_mean_with_an_absent_member_answers_its_step() {
    let falling = ok(fpl::mk_decay(
        0.9,
        0.1,
        moment(150),
        Duration::hours(100),
        None,
    ));
    let flat = ok(fpl::mk_flat(0.66));
    let members = [flat, fpl::mk_absent(), falling].map(|term| (1.0, term));
    answers_its_steps(&closed(&ok(fpl::mk_mean(
        members_of(members.to_vec()),
        -4.0,
    ))));
}

/// From each of three instants, `next_change` is exact and names the first
/// microsecond at which the observed value differs.
fn answers_its_steps(term: &Closed) {
    let env = Env::new();
    for now in [moment(60), moment(80), moment(120)] {
        let next = next_change(term, now, &env, Observation::PERCENT);
        assert!(next.exact);
        let at = next.at.expect("a falling term changes");
        let seen = |at| seen(term, at, &env, Observation::PERCENT);
        assert_ne!(seen(at), seen(now), "a step at {at}");
        assert_eq!(seen(at - Duration::microseconds(1)), seen(now));
    }
}

/// Folding time onto a cycle, or windowing a flat term, moves nothing.
#[test]
fn a_cycle_or_a_window_of_a_flat_term_never_changes() {
    let flat = ok(fpl::mk_flat(0.25));
    let cycle = ok(fpl::mk_periodic(
        Duration::hours(24),
        moment(0),
        flat.clone(),
    ));
    let window = ok(fpl::mk_within(Duration::hours(24), -4.0, flat));
    for term in [cycle, window] {
        let next = next_change(&closed(&term), moment(3), &Env::new(), Observation::PERCENT);
        assert_eq!(
            next,
            NextChange {
                at: None,
                exact: true
            },
            "{term:?}"
        );
    }
}
