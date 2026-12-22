//! The link reading of the gains of a situation (SPEC §7.6, laws 210 to
//! 220), and its worked examples.
//!
//! A scene holds one situation, `ledger`, whose course is the flat level `b`
//! and that was judged at `b` some hours before now. Each gain is an action
//! that closes a share of the shortfall of the situation, and it is done once
//! or it recurs.

use std::collections::BTreeMap;

use chrono::Duration;
use prodrome::fpl::{self, Closed, Env, Instant, Prodrome};
use prodrome::plan::{
    self, Action, Actions, Anchors, Bound, Course, Fulfillment, Key, Level, Likelihood, Move,
    Objective, Plan, Share, Situations, Unshared, PLAN_EXPONENT,
};
use prodrome::term::{expand, Bodies, CurvePoint, Expanded, LIMIT};
use proptest::prelude::*;

use crate::common::terms::moment;

const SITUATION: &str = "ledger";
const GAINS: [&str; 5] = ["alpha", "beta", "delta", "epsilon", "zeta"];
const COSTS: [&str; 3] = ["eta", "theta", "iota"];

fn key(todo: &str) -> Key {
    Key::new(Prodrome::Legacy, todo)
}

fn closed(term: &prodrome::term::Term) -> Closed {
    Closed::of(term).expect("the terms of a scene hold no Ref and no Call")
}

fn the_move(bound: Bound) -> Move {
    Move {
        bound,
        likelihood: Likelihood::new(1.0).expect("a likelihood in (0, 1]"),
    }
}

/// How an action is done.
#[derive(Debug, Clone)]
enum How {
    Once,
    /// A function that falls in a line from 1 at a pass to 0 `lead` hours
    /// later, and the age in hours of the pass at the judgment.
    Every {
        lead: i64,
        age: i64,
    },
}

/// A gain of the situation: the share that it closes, how it is done, and the
/// day after now at which the plan does it.
#[derive(Debug, Clone)]
struct GainSpec {
    share: f64,
    how: How,
    day: Option<u32>,
}

fn a_gain() -> impl Strategy<Value = GainSpec> {
    let how = prop_oneof![
        Just(How::Once),
        (24i64..400, 0i64..800).prop_map(|(lead, age)| How::Every { lead, age }),
    ];
    (a_share(), how, prop::option::of(0u32..40)).prop_map(|(share, how, day)| GainSpec {
        share,
        how,
        day,
    })
}

/// A share, with the share 1 drawn often.
fn a_share() -> impl Strategy<Value = f64> {
    prop_oneof![1 => Just(1.0), 4 => 0.001f64..=1.0]
}

/// A cost: the level that it holds the situation under, and its day.
type CostSpec = (f64, Option<u32>);

struct Scene {
    tree: Expanded,
    situations: Situations,
    actions: Actions,
    env: Env,
    anchors: Anchors,
    plan: Plan,
}

impl Scene {
    /// The scene of the situation judged at `b` `judged` hours before now.
    /// The gain `i` has the name `GAINS[slots[i]]`.
    fn new(b: f64, judged: i64, gains: &[GainSpec], slots: &[usize], costs: &[CostSpec]) -> Scene {
        let situation = key(SITUATION);
        let course = Course::Open(closed(&fpl::mk_flat(b).expect("a flat level")));
        let mut env = Env::default();
        let mut actions = Vec::new();
        let mut anchors = Anchors::default();
        let mut plan = Plan::new();
        anchors.judged.insert(situation.clone(), moment(-judged));
        for (gain, slot) in gains.iter().zip(slots) {
            let name = GAINS[*slot];
            let share = Share::new(gain.share).expect("a share in (0, 1]");
            let moves = BTreeMap::from([(situation.clone(), the_move(Bound::Closes { share }))]);
            actions.push((key(name), Action::Open(moves)));
            if let How::Every { lead, age } = gain.how {
                let point = |at, value| CurvePoint {
                    at,
                    value,
                    label: String::new(),
                };
                let decay = fpl::mk_curve(vec![point(moment(0), 1.0), point(moment(lead), 0.0)])
                    .expect("a curve");
                let pending = fpl::mk_flat(0.0).expect("a flat level");
                let recur = fpl::mk_recur(name.to_owned(), moment(0), decay, pending)
                    .expect("a recurrence");
                anchors.fulfillments.insert(
                    key(name),
                    Fulfillment::Recurring {
                        todo: name.to_owned(),
                        term: closed(&recur),
                    },
                );
                env.tended
                    .entry(name.to_owned())
                    .or_default()
                    .insert(moment(-judged - age));
            }
            if let Some(day) = gain.day {
                plan.insert(key(name), day);
            }
        }
        for ((level, day), name) in costs.iter().zip(COSTS) {
            let level = Level::new(*level).expect("a level in [0, 1]");
            let moves = BTreeMap::from([(situation.clone(), the_move(Bound::AtMost { level }))]);
            actions.push((key(name), Action::Open(moves)));
            if let Some(day) = day {
                plan.insert(key(name), *day);
            }
        }
        let leaf = plan::leaf(&situation).expect("a key that is a todo id");
        Scene {
            tree: expand(&leaf, &Bodies::default(), LIMIT),
            situations: Situations::from([(situation, course)]),
            actions: actions.into_iter().collect(),
            env,
            anchors,
            plan,
        }
    }

    fn objective(&self) -> Objective<'_> {
        Objective {
            tree: &self.tree,
            situations: &self.situations,
            actions: &self.actions,
            anchors: &self.anchors,
            env: &self.env,
            envs: &[],
            now: moment(0),
            exponent: PLAN_EXPONENT,
        }
    }

    /// The level of the situation at `at` under `plan`, by the link reading.
    fn level(&self, plan: &Plan, at: Instant) -> f64 {
        self.objective()
            .level(plan, &key(SITUATION), at)
            .expect("the situation has a course that reads a number")
    }
}

/// A link: its share, and the fulfillment of its action at the judgment.
#[derive(Debug, Clone, Copy)]
struct Link {
    share: f64,
    phi: f64,
}

/// The level of a situation judged at `b` with the links `links`, each with
/// the fulfillment of its action.
fn linked_level(b: f64, links: impl IntoIterator<Item = (Link, f64)>) -> f64 {
    plan::linked_level(
        b,
        links
            .into_iter()
            .map(|(link, f)| plan::factor(link.share, link.phi, f))
            .product(),
    )
}

/// The slots of `n` gains in the order that they are given.
fn in_order(n: usize) -> Vec<usize> {
    (0..n).collect()
}

fn some_gains() -> impl Strategy<Value = Vec<GainSpec>> {
    prop::collection::vec(a_gain(), 0..=5)
}

fn a_link() -> impl Strategy<Value = Link> {
    (a_share(), 0.0f64..=1.0).prop_map(|(share, phi)| Link { share, phi })
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 210: the level of a link at the fulfillment that the judgment
    /// counts is the judged level.
    #[test]
    fn law_210_a_link_at_its_anchor_reads_the_judged_level(
        b in 0.0f64..=1.0,
        link in a_link(),
    ) {
        prop_assert!((linked_level(b, [(link, link.phi)]) - b).abs() < 1e-9);
    }

    /// Law 211: the share that the function `share` gives for a level takes
    /// the situation to that level at the fulfillment 1. It lies in `(0, 1]`.
    #[test]
    fn law_211_the_share_of_a_level_takes_the_situation_to_the_level(
        b in 0.0f64..0.99,
        rise in 0.001f64..=1.0,
        phi in 0.0f64..0.99,
    ) {
        let d = b + (1.0 - b) * rise;
        let share = plan::share(1.0 - b, 1.0 - d, phi).expect("phi is below 1");
        prop_assert!(share > 0.0 && share <= 1.0 + 1e-12, "share {share}");
        let read = linked_level(b, [(Link { share, phi }, 1.0)]);
        prop_assert!((read - d).abs() < 1e-9);
    }

    /// Law 212: the level of a link does not fall as the fulfillment rises.
    /// Where it is above 0, it is a line in the fulfillment.
    #[test]
    fn law_212_a_link_does_not_fall(
        b in 0.0f64..0.99,
        link in a_link(),
        (low, high) in (0.0f64..=1.0, 0.0f64..=1.0),
    ) {
        let (low, high) = if low <= high { (low, high) } else { (high, low) };
        let read = |f| linked_level(b, [(link, f)]);
        prop_assert!(read(low) <= read(high) + 1e-12);
        let start = read(0.0);
        if start > 0.0 {
            let line = start + (read(1.0) - start) * high;
            prop_assert!((read(high) - line).abs() < 1e-9);
        }
    }

    /// Law 213: the level of a link lies in `[0, 1]`.
    #[test]
    fn law_213_a_link_reads_a_level(
        b in 0.0f64..=1.0,
        link in a_link(),
        f in 0.0f64..=1.0,
    ) {
        let level = linked_level(b, [(link, f)]);
        prop_assert!((0.0..=1.0).contains(&level), "level {level}");
    }

    /// Law 214: where the judgment counts the action as done, the link never
    /// takes the situation above the judged level, and no share takes it to a
    /// higher level.
    #[test]
    fn law_214_a_judgment_that_counts_the_action_as_done_leaves_no_gain(
        b in 0.0f64..0.99,
        rise in 0.001f64..=1.0,
        share in a_share(),
        lead in 24i64..400,
        judged in 1i64..200,
        day in prop::option::of(0u32..40),
        at in -300i64..900,
    ) {
        let d = b + (1.0 - b) * rise;
        prop_assert!(plan::share(1.0 - b, 1.0 - d, 1.0).is_none());
        let gain = GainSpec { share, how: How::Every { lead, age: 0 }, day };
        let scene = Scene::new(b, judged, &[gain], &[0], &[]);
        let level = scene.level(&scene.plan, moment(at.max(-judged)));
        prop_assert!(level <= b + 1e-12, "{level} > {b}");
        // The action is done again at the end of its day, so its fulfillment
        // is 1 as it was at the judgment.
        if let Some(day) = day {
            let done = scene.level(&scene.plan, moment(i64::from(day) * 24));
            prop_assert!((done - b).abs() < 1e-9, "{done} != {b}");
        }
        let to = Level::new(d).expect("a level");
        let shared = scene.objective().share(&key(GAINS[0]), &key(SITUATION), to);
        prop_assert!(matches!(shared, Err(Unshared::Counted)), "{shared:?}");
    }

    /// Law 215: at the instant of the judgment, the situation reads the
    /// judged level, whatever the links.
    #[test]
    fn law_215_the_level_at_the_judgment_is_the_judged_level(
        b in 0.0f64..=1.0,
        judged in 1i64..200,
        gains in some_gains(),
    ) {
        let scene = Scene::new(b, judged, &gains, &in_order(gains.len()), &[]);
        let level = scene.level(&scene.plan, moment(-judged));
        prop_assert!((level - b).abs() < 1e-9, "{level} != {b}");
    }

    /// Law 216: a new link whose todo is open leaves the present level as it
    /// was.
    #[test]
    fn law_216_a_new_link_leaves_the_present_level(
        b in 0.0f64..0.99,
        share in a_share(),
        judged in 1i64..200,
        gains in some_gains(),
    ) {
        prop_assume!(gains.len() < 5);
        let before = Scene::new(b, judged, &gains, &in_order(gains.len()), &[]);
        let new = GainSpec { share, how: How::Once, day: None };
        let mut more = gains.clone();
        more.push(new);
        let after = Scene::new(b, judged, &more, &in_order(more.len()), &[]);
        let (was, is) = (
            before.level(&before.plan, moment(0)),
            after.level(&after.plan, moment(0)),
        );
        prop_assert!((was - is).abs() < 1e-12, "{was} != {is}");
    }

    /// Law 216: raising the fulfillment of one link never lowers the level.
    #[test]
    fn law_216_raising_a_fulfillment_never_lowers_the_level(
        b in 0.0f64..0.99,
        links in prop::collection::vec((a_link(), 0.0f64..=1.0), 1..=5),
        which in 0usize..5,
        rise in 0.0f64..=1.0,
    ) {
        let mut raised = links.clone();
        let one = which % raised.len();
        raised[one].1 += (1.0 - raised[one].1) * rise;
        prop_assert!(linked_level(b, links) <= linked_level(b, raised) + 1e-12);
    }

    /// Law 217: the level does not depend on the order of the links.
    #[test]
    fn law_217_the_order_of_the_links_does_not_matter(
        b in 0.0f64..=1.0,
        judged in 1i64..200,
        gains in some_gains(),
        slots in Just(in_order(5)).prop_shuffle(),
        at in -300i64..900,
    ) {
        let first = Scene::new(b, judged, &gains, &in_order(gains.len()), &[]);
        let second = Scene::new(b, judged, &gains, &slots, &[]);
        let (one, two) = (
            first.level(&first.plan, moment(at)),
            second.level(&second.plan, moment(at)),
        );
        prop_assert!((one - two).abs() < 1e-9, "{one} != {two}");
    }

    /// Law 218: the level lies in `[0, 1]`, for any links, plan and instant.
    #[test]
    fn law_218_the_level_with_several_links_is_a_level(
        b in 0.0f64..=1.0,
        judged in 1i64..200,
        gains in some_gains(),
        at in -300i64..900,
    ) {
        let scene = Scene::new(b, judged, &gains, &in_order(gains.len()), &[]);
        let level = scene.level(&scene.plan, moment(at));
        prop_assert!((0.0..=1.0).contains(&level), "level {level}");
    }

    /// Law 219: with no gain, the level is the course under the ceiling of the
    /// costs that are done.
    #[test]
    fn law_219_no_link_gives_no_effect(
        b in 0.0f64..=1.0,
        judged in 1i64..200,
        costs in prop::collection::vec((0.0f64..=1.0, prop::option::of(0u32..40)), 0..=3),
        at in -300i64..900,
    ) {
        let scene = Scene::new(b, judged, &[], &[], &costs);
        let level = scene.level(&scene.plan, moment(at));
        let capped = costs
            .iter()
            .filter(|(_, day)| day.is_some_and(|day| i64::from(day) * 24 <= at))
            .fold(b, |least, (cap, _)| least.min(*cap));
        prop_assert_eq!(level, capped);
    }

    /// Law 220: with a gain that is done once, the fulfillments 0 and 1, and
    /// the anchor at the fulfillment 0, the link reads the judged level, and
    /// its level once the gain is done.
    #[test]
    fn law_220_a_gain_done_once_reads_the_judged_level_and_then_its_level(
        b in 0.0f64..0.99,
        rise in 0.001f64..=1.0,
        judged in 1i64..200,
        day in 0u32..40,
        early in 0i64..24,
        late in 0i64..400,
    ) {
        let d = b + (1.0 - b) * rise;
        let gain = GainSpec { share: share_of(b, d, 0.0), how: How::Once, day: Some(day) };
        let scene = Scene::new(b, judged, &[gain], &[0], &[]);
        let done = i64::from(day) * 24;
        let before = scene.level(&scene.plan, moment(done - 1 - early));
        let after = scene.level(&scene.plan, moment(done + late));
        prop_assert!((before - b).abs() < 1e-9, "{before} != {b}");
        prop_assert!((after - d).abs() < 1e-9, "{after} != {d}");
    }

    /// Law 244, for a todo that recurs too: the share that the writer gives
    /// for a level takes the situation to that level with the action done
    /// now, whatever other links it has and whatever their todos did.
    #[test]
    fn law_244_a_share_takes_the_situation_to_the_level_that_was_said(
        b in 0.0f64..0.99,
        judged in 1i64..200,
        gains in prop::collection::vec(a_gain(), 1..=5),
        to in 0.0f64..=1.0,
    ) {
        let mut gains = gains;
        let slots = in_order(gains.len());
        let nothing = Plan::new();
        let before = Scene::new(b, judged, &gains, &slots, &[]);
        let level = Level::new(to).expect("a level");
        match before.objective().share(&key(GAINS[0]), &key(SITUATION), level) {
            Ok(share) => {
                gains[0].share = share.get();
                let after = Scene::new(b, judged, &gains, &slots, &[]);
                let read = after.level(&first(1), moment(0));
                prop_assert!((read - to).abs() < 1e-9, "{read} != {to}");
            }
            Err(Unshared::NotAbove { now }) => {
                prop_assert!(to <= now);
                let others = Scene::new(b, judged, &gains[1..], &slots[1..], &[]);
                let read = others.level(&nothing, moment(0));
                prop_assert!((read - now).abs() < 1e-12, "{read} != {now}");
            }
            Err(Unshared::Counted) => {
                let counted = matches!(gains[0].how, How::Every { .. });
                prop_assert!(counted);
            }
            Err(Unshared::Refused(error)) => prop_assert!(false, "{error}"),
        }
    }
}

/// The share that takes a situation from the level `b` to the level `d`, where
/// the judgment counts the fulfillment `phi` of the action.
fn share_of(b: f64, d: f64, phi: f64) -> f64 {
    plan::share(1.0 - b, 1.0 - d, phi)
        .expect("phi is below 1")
        .min(1.0)
}

/// A scene of one-off gains to the given levels, judged at `b`.
fn one_offs(b: f64, levels: &[f64]) -> Scene {
    let gains: Vec<GainSpec> = levels
        .iter()
        .map(|level| GainSpec {
            share: share_of(b, *level, 0.0),
            how: How::Once,
            day: None,
        })
        .collect();
    Scene::new(b, 24, &gains, &in_order(gains.len()), &[])
}

/// The plan that does the first `n` gains of a scene now.
fn first(n: usize) -> Plan {
    GAINS.iter().take(n).map(|name| (key(name), 0)).collect()
}

fn close(value: f64, expected: f64) {
    assert!((value - expected).abs() < 0.001, "{value} != {expected}");
}

/// The worked examples of SPEC §7.6, the link reading: two gains of one
/// situation judged at 0.5, and a recurring action that is due every 7 days.
#[test]
fn the_worked_examples_of_the_link_reading() {
    let tomorrow = moment(24);
    for (levels, both, gain) in [([0.8, 0.8], 0.92, 0.12), ([0.8, 0.6], 0.84, 0.04)] {
        let scene = one_offs(0.5, &levels);
        close(scene.level(&Plan::new(), tomorrow), 0.5);
        close(scene.level(&first(2), tomorrow), both);
        close(
            scene.level(&first(2), tomorrow) - scene.level(&first(1), tomorrow),
            gain,
        );
    }

    // The action recurs every 7 days: its fulfillment falls in a line from 1
    // at a pass to 0 14 days later, so it is 0.5 at the due day. The
    // situation was judged at 0.6 on a due day, where the previous pass was
    // 7 days before, and its level with the action done is 0.95. Then
    // `δ = 0.9333`, `L0 = 0.25`, and the level is `0.25 + 0.7 f`. The last
    // pass is `age` days before now.
    let day = Duration::days(1);
    let gains_of_age = |age: i64| {
        let mut scene = Scene::new(
            0.6,
            24 * (age + 1),
            &[GainSpec {
                share: share_of(0.6, 0.95, 0.5),
                how: How::Every {
                    lead: 14 * 24,
                    age: 7 * 24,
                },
                day: None,
            }],
            &[0],
            &[],
        );
        // The pass after the judgment, `age` days before now.
        scene
            .env
            .tended
            .entry(GAINS[0].to_owned())
            .or_default()
            .insert(moment(0) - day * i32::try_from(age).expect("a small age"));
        scene
    };
    let at = |scene: &Scene, plan: &Plan| {
        let objective = scene.objective();
        let done = objective
            .expected(plan, &[key(GAINS[0])])
            .expect("the situation counts");
        let alone = objective.value(&Plan::new()).expect("the situation counts");
        done - alone
    };
    let now = first(1);
    for (age, gain) in [
        (0, 0.000),
        (3, 0.132),
        (7, 0.303),
        (8, 0.340),
        (10, 0.415),
        (14, 0.505),
    ] {
        close(at(&gains_of_age(age), &now), gain);
    }
}
