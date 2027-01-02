//! Law 293: `migrate-costs` moves a store from the form of release 0.14.0, and
//! each goal keeps its level at the instant of the move (SPEC §9).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use prodrome::definitions::{Definitions, DefinitionsVocabulary};
use prodrome::event::parse_event;
use prodrome::fpl::instant_of;
use prodrome::groups::Plan;
use prodrome::literal::Datetime;
use prodrome::migrate::{Then, ThenVocabulary};
use prodrome::policy::Untrusted;
use prodrome::reference::Todo;
use prodrome::schema::both::{Both, Union};
use prodrome::schema::side::Side;
use prodrome::store::EventStore;
use prodrome_cli::others::Others;
use prodrome_cli::{open, read};
use proptest::prelude::*;

#[path = "../../core/tests/common/cases.rs"]
mod cases;

mod stores;

use stores::{answer, fresh, write};

/// The day of June of the move.
const NOW: u32 = 15;
const AT: &str = "2026-06-15";

/// What a done todo does to its goal in the old form.
#[derive(Debug, Clone, Copy)]
enum Gain {
    /// The goal loses this share of what it lacks.
    Closes(f64),
    AtLeast(f64),
}

/// A todo of the old form, with one or two goals.
#[derive(Debug, Clone)]
struct Effect {
    gains: BTreeMap<usize, (Gain, f64)>,
    /// The day of June of the deadline. The second number of each gain is the
    /// level of the goal once the deadline has passed.
    deadline: Option<u32>,
    done: Option<u32>,
}

/// The levels of the goals when somebody wrote them, and the todos.
type Written = (Vec<f64>, Vec<Effect>);

fn a_gain() -> impl Strategy<Value = Gain> {
    prop_oneof![
        3 => (0.05f64..=1.0).prop_map(Gain::Closes),
        1 => (0.05f64..=1.0).prop_map(Gain::AtLeast),
    ]
}

fn an_effect() -> impl Strategy<Value = Effect> {
    (
        prop::collection::btree_map(0..3usize, (a_gain(), 0.01f64..0.9), 1..=2),
        prop::option::of(2..28u32),
        prop::option::weighted(0.3, 2..NOW),
    )
        .prop_map(|(gains, deadline, done)| Effect {
            gains,
            deadline: deadline.filter(|day| *day != NOW),
            done,
        })
}

fn a_written() -> impl Strategy<Value = Written> {
    (
        prop::collection::vec(0.01f64..1.0, 3),
        prop::collection::vec(an_effect(), 1..5),
    )
}

/// A day of June at 17:00 for a deadline, as the event text spells it.
fn evening(day: u32) -> String {
    format!("datetime(2026, 6, {day}, 17, 0, 0)")
}

impl Gain {
    fn text(self) -> String {
        let bound = match self {
            Gain::Closes(share) => format!("Closes(share={share:?})"),
            Gain::AtLeast(level) => format!("AtLeast(level={level:?})"),
        };
        format!("Move(bound={bound}, likelihood=1.0)")
    }

    fn apply(self, level: f64) -> f64 {
        match self {
            Gain::Closes(share) => 1.0 - (1.0 - level) * (1.0 - share),
            Gain::AtLeast(least) => level.max(least),
        }
    }
}

impl Effect {
    /// The event of the todo in the old form.
    fn text(&self, todo: &str) -> String {
        let moves: String = self
            .gains
            .iter()
            .map(|(goal, (gain, missed))| {
                let done = gain.text();
                let value = match self.deadline {
                    None => done,
                    Some(_) => format!("Outcome(done={done}, missed={missed:?})"),
                };
                format!("('g{goal}', {value}), ")
            })
            .collect();
        let moves = format!("({})", moves.trim_end());
        let effects = match self.deadline {
            None => format!("Open(moves={moves})"),
            Some(day) => format!("Due(deadline={}, moves={moves})", evening(day)),
        };
        format!(
            "EffectsRevised(todo='{todo}', at=datetime(2026, 6, 1, 1, 0, 0), \
             actor='ada', effects={effects}, note='')"
        )
    }

    /// What the todo did to `goal` by the move, with its instant in hours.
    fn event(&self, goal: usize) -> Option<(u32, Change)> {
        let (gain, missed) = self.gains.get(&goal)?;
        let late = self.deadline.map(|day| day * 24 + 17);
        match self.done.map(|day| day * 24) {
            Some(done) if late.is_none_or(|late| done <= late) => Some((done, Change::Gain(*gain))),
            Some(_) | None => late
                .filter(|late| *late < NOW * 24)
                .map(|late| (late, Change::Missed(*missed))),
        }
    }
}

#[derive(Debug, Clone, Copy)]
enum Change {
    Gain(Gain),
    Missed(f64),
}

/// The level that the old form reads for `goal` at the move: each todo that is
/// done raised it, and each deadline that passed limited it, in the order of
/// the days. A gain and a missed deadline never share an instant.
fn old_level((levels, effects): &Written, goal: usize) -> f64 {
    let mut events: Vec<(u32, Change)> = effects.iter().filter_map(|e| e.event(goal)).collect();
    // On one day a floor comes before a share of what the goal lacks.
    events.sort_by_key(|(at, change)| {
        let rank = match change {
            Change::Gain(Gain::AtLeast(_)) => 0,
            Change::Gain(Gain::Closes(_)) => 1,
            Change::Missed(_) => 2,
        };
        (*at, rank)
    });
    events
        .into_iter()
        .fold(levels[goal], |level, (_, change)| match change {
            Change::Gain(gain) => gain.apply(level),
            Change::Missed(missed) => level.min(missed),
        })
}

/// A store in the old form that holds `written`.
fn old_store((levels, effects): &Written) -> PathBuf {
    let root = fresh();
    answer(&root, &["init", &root.display().to_string()]).expect("a store");
    for (goal, level) in levels.iter().enumerate() {
        let (goal, level) = (format!("g{goal}"), format!("Flat(value={level:?})"));
        let args = ["add", &goal, "--body", "a goal", "--term", &level];
        write(&root, "2026-06-01", &args);
    }
    let mut events = Vec::new();
    for (todo, effect) in effects.iter().enumerate() {
        let todo = format!("t{todo}");
        let args = ["add", &todo, "--body", "a todo", "--term", "Absent()"];
        write(&root, "2026-06-01", &args);
        events.push(effect.text(&todo));
        events.extend(effect.done.map(|day| {
            format!(
                "Completed(todo='{todo}', at=datetime(2026, 6, {day}, 0, 0, 0), \
                 actor='ada', note='')"
            )
        }));
    }
    append(&root, &events);
    root
}

/// Append the events of these texts to the store, as the old build does.
fn append(root: &Path, events: &[String]) {
    let vocabulary =
        Union::new(ThenVocabulary::default(), DefinitionsVocabulary::default()).expect("no clash");
    let store: EventStore<Both<Then<Todo>, Definitions>, _> =
        EventStore::at(root, Untrusted::none(), vocabulary);
    for text in events {
        let event = parse_event::<Then<Todo>>(&ThenVocabulary::default(), text).expect("an event");
        store.append(Both::of(Side::Left(event))).expect("writes");
    }
}

/// The level that the plan of the moved store gives to each goal.
fn levels(root: &Path, goals: &[&str], at: Datetime) -> Vec<f64> {
    let store = open(root, Untrusted::none()).expect("the store opens");
    let rows = read(&store, at, Others::none())
        .expect("the store reads")
        .rows;
    let plan = Plan::read_unpriced(rows.entries(), instant_of(at), rows.stores()).expect("a plan");
    goals
        .iter()
        .map(|goal| {
            let row = rows.entries().iter().find(|row| row.key.as_str() == *goal);
            plan.level(&prodrome::groups::located(row.expect("the goal")))
                .expect("a level")
        })
        .collect()
}

fn migrate_costs(root: &Path, at: &str) -> String {
    write(root, at, &["migrate-costs"])
}

/// The deadline that `show` prints of `todo`.
fn deadline(root: &Path, todo: &str, at: &str) -> Option<String> {
    let shown = answer(root, &["show", todo, "--at", at]).expect("the todo");
    let line = shown.lines().find_map(|line| line.strip_prefix("deadline"));
    line.map(|day| day.trim().to_owned())
}

fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    std::fs::read_dir(root.join("objects"))
        .expect("the objects")
        .map(|file| file.expect("a file").path())
        .map(|path| (path.clone(), std::fs::read(path).expect("the bytes")))
        .collect()
}

proptest! {
    #![proptest_config(cases::cases(128))]

    /// Law 293: each goal reads after the move what the old form read, or the
    /// floor 0.001. The old form is gone, so a second run writes nothing. A
    /// dry run prints the same changes and writes nothing. An open todo that
    /// costs a goal keeps its deadline, and then the one that the owner gives
    /// it.
    #[test]
    fn law_293_the_move_keeps_each_level(written in a_written()) {
        let root = old_store(&written);
        let before = files(&root);
        let dry = write(&root, AT, &["migrate-costs", "--dry-run"]);
        prop_assert!(dry.ends_with("nothing was written"), "{dry}");
        prop_assert_eq!(files(&root), before);

        let said = migrate_costs(&root, AT);
        let changes = said.rsplit_once("wrote ").expect("the counts").0;
        prop_assert!(dry.contains(changes), "{dry}\n{said}");
        let now = Datetime::new(2026, 6, NOW, 0, 0, 0, 0).expect("an instant");
        for (goal, level) in levels(&root, &["g0", "g1", "g2"], now).into_iter().enumerate() {
            let wanted = old_level(&written, goal).max(0.001);
            prop_assert!((level - wanted).abs() < 1e-9, "g{goal}: {level} for {wanted}\n{said}");
        }
        prop_assert_eq!(
            migrate_costs(&root, AT),
            "wrote 0 events and removed 0 of the old form"
        );

        for (todo, effect) in written.1.iter().enumerate() {
            let todo = format!("t{todo}");
            let shown = answer(&root, &["show", &todo, "--at", AT]).expect("the todo");
            let Some(day) = effect.deadline.filter(|_| shown.contains("holds down")) else {
                continue;
            };
            prop_assert_eq!(
                deadline(&root, &todo, AT),
                Some(format!("2026-06-{day:02}T17:00:00"))
            );
            let moved = ["revise", &todo, "--deadline", "2026-06-29"];
            write(&root, "2026-06-16", &moved);
            prop_assert_eq!(
                deadline(&root, &todo, "2026-06-17"),
                Some("2026-06-29T17:00:00".to_owned())
            );
        }
        std::fs::remove_dir_all(&root).expect("the store goes");
    }
}

/// A copy of the store `name` of `fixtures/`, which an old build wrote.
fn fixture(name: &str) -> PathBuf {
    let root = fresh();
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::create_dir_all(root.join("objects")).expect("a directory");
    for (path, bytes) in files(&from) {
        let name = path.file_name().expect("a name");
        std::fs::write(root.join("objects").join(name), bytes).expect("the copy");
    }
    root
}

/// Law 293, by hand: the levels that release 0.14.0 printed for the plan of a
/// move of house, and the deadline of a todo that somebody missed.
#[test]
fn the_plan_of_a_move_of_house_keeps_its_levels() {
    let root = fixture("moves-form");
    migrate_costs(&root, "2026-06-01T12:00:00");
    let at = Datetime::new(2026, 6, 1, 12, 0, 0, 0).expect("an instant");
    let goals = ["garden", "heating", "kitchen", "move", "permit"];
    let wanted = ["0.850", "0.900", "0.400", "0.394", "0.300"];
    let read = levels(&root, &goals, at);
    let read: Vec<String> = read.iter().map(|level| format!("{level:.3}")).collect();
    assert_eq!(read, wanted);
    let due = deadline(&root, "fee", "2026-06-01T12:00:00");
    assert_eq!(due.as_deref(), Some("2026-05-20T17:00:00"));
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// A store that `migrate-work` of release 0.14.0 moved goes on with
/// `migrate-costs`. The levels are those that release 0.14.0 printed.
#[test]
fn a_store_that_migrate_work_moved_goes_on() {
    let root = fixture("worked-form");
    migrate_costs(&root, "2026-12-06T12:00:00");
    let at = Datetime::new(2026, 12, 6, 12, 0, 0, 0).expect("an instant");
    let goals = ["latency", "launch", "program", "release"];
    let read = levels(&root, &goals, at);
    let read: Vec<String> = read.iter().map(|level| format!("{level:.3}")).collect();
    assert_eq!(read, ["0.450", "0.500", "0.517", "0.900"]);
    std::fs::remove_dir_all(&root).expect("the store goes");
}

/// The verb does not guess in a store that holds both forms: somebody merged an
/// old copy into a moved one.
#[test]
fn a_store_that_holds_both_forms_is_refused() {
    let effect = |share| Effect {
        gains: BTreeMap::from([(0, (Gain::Closes(share), 0.1))]),
        deadline: None,
        done: None,
    };
    let root = old_store(&(vec![0.4, 0.5, 0.6], vec![effect(0.5)]));
    migrate_costs(&root, AT);
    append(&root, &[effect(0.2).text("t0")]);
    let before = files(&root);
    let refused = answer(&root, &["migrate-costs", "--actor", "ada", "--at", AT])
        .expect_err("both forms are in the store");
    assert!(refused.contains("nothing was written"), "{refused}");
    assert_eq!(files(&root), before);
    std::fs::remove_dir_all(&root).expect("the store goes");
}
