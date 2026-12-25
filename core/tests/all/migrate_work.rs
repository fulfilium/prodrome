//! Law 252: `migrate` moves the links of a store in the form of
//! `migrate-links` to the effects of the todos (SPEC §9). The records of the
//! stores have a payload of their own, so the function reads no field of the
//! reference payload.

use std::collections::BTreeMap;

use prodrome::event::{Actor, Authored, Level, TodoEvent};
use prodrome::fpl::{instant_of, mk_flat, Library, Stores};
use prodrome::groups::{in_force, located, Moves, Plan};
use prodrome::literal::codec::{Constructor, Literal};
use prodrome::literal::Datetime;
use prodrome::migrate::{migrate, Migrated, Refused};
use prodrome::payload::Payload;
use prodrome::policy::Untrusted;
use prodrome::term::Term;
use prodrome::view::{read_with, Read};
use proptest::prelude::*;

use crate::common::cases::cases;
use crate::common::chain_of;
use crate::common::links_form::{
    a_due, a_step, entry, evening, hour, id, level, links, old_events, same, wanted, Due, Step,
    DUE, NEWER,
};

/// A record of an application: the function of the todo, and a title.
#[derive(Debug, Clone, PartialEq, Literal)]
struct Errand {
    title: String,
    reads: Option<Term>,
}

impl Payload for Errand {
    const VOCABULARY: &'static [Constructor] = &[];

    fn spec(&self) -> Option<&Term> {
        self.reads.as_ref()
    }

    fn body(&self) -> &str {
        &self.title
    }

    fn checklist_len(&self) -> usize {
        0
    }
}

type Event = TodoEvent<Errand>;

fn authored(todo: &str, at: Datetime, reads: Term) -> Event {
    TodoEvent::Authored(Box::new(Authored {
        todo: id(todo),
        at,
        actor: Actor::new("ada").expect("an actor"),
        payload: Errand {
            title: "an errand".to_owned(),
            reads: Some(reads),
        },
    }))
}

/// The rows of the store that holds `log`, and the stores that they read.
fn rows(log: &[Event], at: Datetime) -> Read<Event> {
    let none = Stores::new();
    read_with(
        &chain_of(log),
        &Library::new(),
        at,
        &Untrusted::none(),
        &none,
    )
    .expect("folds")
}

/// What `migrate` gives for the store that holds `log`.
fn moved(
    log: &[Event],
    at: Datetime,
    levels: BTreeMap<String, Level>,
) -> Result<Migrated<Errand>, Refused> {
    let (read, policy) = (rows(log, at), Untrusted::none());
    let nodes = chain_of(log);
    migrate(
        &nodes,
        &read.entries,
        &read.set,
        &policy,
        at,
        "ada",
        "",
        levels,
    )
}

/// The level that the plan gives to the goal `name`.
fn level_of(read: &Read<Event>, at: Datetime, name: &str) -> f64 {
    let moves = Moves::of(&read.entries);
    Plan::read_unpriced(&read.entries, instant_of(at), &moves, &read.set)
        .expect("a plan")
        .level(&located(entry(&read.entries, name)))
        .expect("the goal has a level")
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 252: `migrate` moves each link of the latest group of each goal
    /// into the effects of its todo, as the share `1 − d` of the offset `d`,
    /// with the missed level and the deadline of the todo. A link of the
    /// offset 0 takes the share of the level that `levels` states, and with no
    /// level the function refuses it. A link of the offset 1 takes the share
    /// of its level too, and with no level no event writes it. The function of
    /// each goal is then its own reading, at the level that the finished work
    /// gives. A second call gives no event.
    #[test]
    fn law_252_migrate_keeps_each_link_and_each_level(
        judged in [0.05f64..0.95, 0.05f64..0.95],
        dues in prop::collection::vec(a_due(), 4),
        script in prop::collection::vec(a_step(), 0..14),
        ones in [prop::array::uniform4(any::<bool>()), prop::array::uniform4(any::<bool>())],
    ) {
        let (mut log, goals) = old_events(authored, judged, &dues, &script);
        let at = hour(100);
        let wanted = wanted(&goals, &dues, &ones);
        if !wanted.needed.is_empty() {
            prop_assert_eq!(moved(&log, at, BTreeMap::new()), Err(Refused::Unstated(wanted.needed)));
        }
        let done = moved(&log, at, wanted.levels).expect("moves");
        prop_assert_eq!(done.written, wanted.links.iter().map(BTreeMap::len).sum::<usize>());
        prop_assert_eq!(done.left_out, wanted.left_out);
        prop_assert_eq!(done.undecided, Vec::<String>::new());
        log.extend(done.events);

        let read = rows(&log, at);
        for (todo, wanted) in wanted.links.iter().enumerate() {
            let (deadline, links) = links(&read.entries, &format!("t{todo}"));
            same(&links, wanted)?;
            let due = match dues[todo] {
                Due::Never => None,
                Due::Effects(_) => Some(evening(DUE)),
                Due::Function(_) => Some(evening(NEWER)),
            };
            if !wanted.is_empty() {
                prop_assert_eq!(deadline, due);
            }
        }
        for (number, goal) in goals.iter().enumerate().filter(|(_, goal)| !goal.dropped) {
            let name = format!("g{number}");
            let left: f64 = goal
                .done
                .iter()
                .filter_map(|todo| wanted.links[*todo].get(&name))
                .map(|(share, _)| 1.0 - share)
                .product();
            let wanted = 1.0 - (1.0 - goal.judged) * left;
            let level = level_of(&read, at, &name);
            prop_assert!((level - wanted).abs() <= 1e-9, "{name}: {level} != {wanted}");
            if !goal.links.is_empty() {
                let own = in_force(entry(&read.entries, &name).spec(), instant_of(at));
                prop_assert_eq!(own, &mk_flat(level).expect("a level"));
            }
        }
        let again = moved(&log, hour(101), BTreeMap::new()).expect("moves nothing");
        prop_assert_eq!(again.events, Vec::<Event>::new());
    }
}

/// A key of `levels` that is no link, a level for a link whose offset states
/// its gain, and a level that is not above the level of the goal are refused.
#[test]
fn a_level_that_no_link_needs_is_refused() {
    let script = [Step::Links(0, 0, 0.0), Step::Links(0, 1, 0.5)];
    let (log, _) = old_events(authored, [0.5, 0.5], &[Due::Never; 4], &script);
    let call = |levels: &[(&str, f64)]| {
        let levels = levels
            .iter()
            .map(|(key, at)| ((*key).to_owned(), level(*at)));
        moved(&log, hour(100), levels.collect())
    };
    for key in ["g0<t1", "g1<t0"] {
        assert_eq!(
            call(&[("g0<t0", 0.9), (key, 0.9)]),
            Err(Refused::Needless(key.to_owned()))
        );
    }
    assert_eq!(
        call(&[("g0<t0", 0.5)]),
        Err(Refused::NotAbove {
            key: "g0<t0".to_owned(),
            done: level(0.5),
            own: 0.5
        })
    );
}
