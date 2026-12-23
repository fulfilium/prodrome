//! The entries of a todo (SPEC §4, `EntryRevised`; SPEC §6, the entry
//! registers and the context of a todo).

use std::collections::{BTreeMap, BTreeSet};

use crate::common::cases::cases;
use crate::common::entries::{a_revision, entry_id, revised};
use crate::registers::{at, read_vectors, Prodrome, Vectors};
use prodrome::context::context;
use prodrome::event::{
    canonical_envelope, mk_effects_revised, mk_entry_revised, mk_sealed, parse_envelope, Bound,
    Effects, Entry, EntryKind, EntryRevised, EntryState, Hash, Level, Likelihood, Move, TodoEvent,
    TodoId, Word,
};
use prodrome::fold::{read, Kind, Product};
use prodrome::fpl::instant_of;
use prodrome::group::{Edge, Group, ALL_OF};
use prodrome::groups::Groups;
use prodrome::policy::Everything;
use prodrome::reference::Todo;
use prodrome::registers::fold;
use proptest::prelude::*;

type Event = TodoEvent<Todo>;

proptest! {
    #![proptest_config(cases(256))]

    /// Law 190: an `EntryRevised` prints and parses back to itself, for each
    /// kind, each state and any words.
    #[test]
    fn entry_revised_prints_and_parses_back(revised in a_revision()) {
        let envelope = mk_sealed(None, TodoEvent::<Todo>::EntryRevised(revised));
        let parsed = parse_envelope::<TodoEvent<Todo>>(&Default::default(), &canonical_envelope(&envelope))
            .expect("a canonical print parses");
        prop_assert_eq!(parsed, envelope);
    }
}

/// Laws 190 to 192, on `conformance/entries.py`.
#[test]
fn the_entry_vectors_read_as_frozen() {
    read_vectors(Vectors::Entries);
}

/// One write of a run: the number that fixes its revision
/// (`entries::revision`), and the earlier writes that its writer held, one
/// bit for each.
type Act = (u32, u16);

/// The most acts of a run, so that each has a day of its own.
const RUN: usize = 9;

/// A run of acts, each over the earlier writes that its writer held, and
/// the keys that order the joins of the run.
fn a_run() -> impl Strategy<Value = (Vec<Act>, Vec<u32>)> {
    (
        prop::collection::vec((0u32..999, any::<u16>()), 1..=RUN),
        prop::collection::vec(any::<u32>(), RUN),
    )
}

/// What an entry of a run reads, as the registers read it: the id, the kind
/// and the words of each candidate that leaves the entry in force.
fn printed(entries: &[Entry]) -> BTreeSet<(Hash, &'static str, String)> {
    entries
        .iter()
        .map(|entry| {
            (
                entry.id,
                entry.kind.as_str(),
                entry.words.as_str().to_owned(),
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(cases(2_000))]

    /// Law 191: the register of an entry holds the writes to the entry that
    /// no other write to it descends from. For a run of revisions of three
    /// entries, each written over the writes that its writer held, the
    /// entries in force are the revisions in force among those writes, the
    /// entries with a conflict are those with two such writes, and the join of
    /// the writes in any order gives the same registers.
    #[test]
    fn an_entry_register_holds_the_writes_that_nothing_in_it_descends_from(
        (acts, keys) in a_run(),
    ) {
        let mut p = Prodrome::new();
        let mut names: Vec<Hash> = Vec::new();
        let mut revisions: Vec<EntryRevised> = Vec::new();
        for (index, (text, held)) in acts.iter().enumerate() {
            let deps: Vec<&Hash> = (0..index).filter(|dep| held >> dep & 1 == 1).map(|dep| &names[dep]).collect();
            let revision = revised("alpha", at(index as u32 + 1), "ada", *text, "");
            names.push(p.write(&deps, TodoEvent::EntryRevised(revision.clone())));
            revisions.push(revision);
        }
        // The model: the writes that descend from each write, by the held
        // writes only.
        let mut below: Vec<BTreeSet<usize>> = Vec::new();
        for (index, (_, held)) in acts.iter().enumerate() {
            let mut reach = BTreeSet::new();
            for dep in (0..index).filter(|dep| held >> dep & 1 == 1) {
                reach.insert(dep);
                reach.extend(below[dep].iter().copied());
            }
            below.push(reach);
        }
        let mut heads: BTreeMap<Hash, Vec<usize>> = BTreeMap::new();
        for index in 0..acts.len() {
            let id = revisions[index].entry.id;
            let settled = (0..acts.len()).any(|later| {
                revisions[later].entry.id == id && below[later].contains(&index)
            });
            if !settled {
                heads.entry(id).or_default().push(index);
            }
        }
        let expected_in_force: Vec<Entry> = heads
            .values()
            .flatten()
            .filter_map(|index| revisions[*index].in_force().cloned())
            .collect();
        let expected_conflicts: BTreeMap<Kind, BTreeSet<Hash>> = heads
            .iter()
            .filter(|(_, writes)| writes.len() > 1)
            .map(|(id, writes)| {
                (Kind::Entry(*id), writes.iter().map(|index| names[*index]).collect())
            })
            .collect();

        let state = fold(&p.nodes());
        let (_, stream) = state.entities().next().expect("alpha");
        let registers = read(stream, None, &Everything);
        prop_assert_eq!(printed(&registers.entries_in_force()), printed(&expected_in_force));
        let conflicts: BTreeMap<Kind, BTreeSet<Hash>> = registers
            .conflicts()
            .into_iter()
            .map(|(kind, writes)| (kind, writes.into_iter().collect()))
            .collect();
        prop_assert_eq!(conflicts, expected_conflicts);

        let mut order: Vec<usize> = (0..stream.len()).collect();
        order.sort_by_key(|index| keys[*index]);
        let mut joined = <prodrome::fold::Registers<'_, Todo> as Product>::of_stream(stream);
        for index in order {
            joined.join(&stream[index]);
        }
        prop_assert_eq!(joined, registers);
    }
}

proptest! {
    #![proptest_config(cases(2_000))]

    /// Law 192: a retirement and a revision of one entry that two writers
    /// write over the same heads are a conflict, and neither is lost. The
    /// entry stays in force with the words of the revision, the register names
    /// both writes, and a write over both heads settles the entry.
    #[test]
    fn a_retirement_and_a_revision_over_the_same_heads_are_a_conflict(
        prior in 0usize..3,
        (kind, words) in (prop::sample::select(EntryKind::ALL.to_vec()), "[a-z]{1,8}"),
        settled in prop::sample::select(EntryState::ALL.to_vec()),
    ) {
        let id = entry_id(0);
        let revise = |day, state: EntryState, words: &str| {
            TodoEvent::EntryRevised(
                mk_entry_revised("alpha", at(day), "ada", id, kind.as_str(), words, state.as_str(), "")
                    .expect("valid"),
            )
        };
        let mut p = Prodrome::new();
        let mut heads: Vec<Hash> = Vec::new();
        for index in 0..prior {
            let deps: Vec<&Hash> = heads.iter().collect();
            let name = p.write(&deps, revise(index as u32 + 1, EntryState::InForce, "before"));
            heads = vec![name];
        }
        let deps: Vec<&Hash> = heads.iter().collect();
        let retired = p.write(&deps, revise(10, EntryState::Retired, "gone"));
        let revised = p.write(&deps, revise(11, EntryState::InForce, &words));
        let mut both = vec![retired, revised];
        both.sort();

        let state = fold(&p.nodes());
        let (_, stream) = state.entities().next().expect("alpha");
        let registers = read(stream, None, &Everything);
        prop_assert_eq!(registers.conflicts(), BTreeMap::from([(Kind::Entry(id), both.clone())]));
        let in_force = registers.entries_in_force();
        prop_assert_eq!(in_force.len(), 1);
        prop_assert_eq!(in_force[0].words.as_str(), words.as_str());

        let both_heads: Vec<&Hash> = both.iter().collect();
        p.write(&both_heads, revise(12, settled, "settled"));
        let state = fold(&p.nodes());
        let (_, stream) = state.entities().next().expect("alpha");
        let registers = read(stream, None, &Everything);
        prop_assert!(registers.conflicts().is_empty());
        let in_force = registers.entries_in_force();
        let expected = match settled {
            EntryState::InForce => vec!["settled"],
            EntryState::Retired => vec![],
        };
        prop_assert_eq!(
            in_force.iter().map(|entry| entry.words.as_str()).collect::<Vec<_>>(),
            expected
        );
    }
}

/// The todos of a world of groups, situations and entries.
const WORLD: usize = 6;

/// A world: for each todo, the todos that it names as members when it is a
/// group, the situations that its effects move and, for some todos, a second
/// concurrent revision of the effects with its own situations; and the runs
/// of entries of each todo. A mask has one bit for each todo.
#[derive(Debug, Clone)]
struct World {
    members: Vec<u8>,
    moves: Vec<(u8, Option<u8>)>,
    entries: Vec<Vec<u32>>,
}

fn a_world() -> impl Strategy<Value = World> {
    (
        prop::collection::vec(any::<u8>(), WORLD),
        prop::collection::vec((any::<u8>(), prop::option::of(any::<u8>())), WORLD),
        prop::collection::vec(prop::collection::vec(0u32..999, 0..4), WORLD),
    )
        .prop_map(|(members, moves, entries)| World {
            members,
            moves,
            entries,
        })
}

fn todo(index: usize) -> TodoId {
    TodoId::new(format!("t{index}")).expect("valid")
}

/// The todos that `mask` names, other than `except`.
fn named(mask: u8, except: usize) -> Vec<usize> {
    (0..WORLD)
        .filter(|bit| *bit != except && mask >> bit & 1 == 1)
        .collect()
}

fn open(situations: &[usize]) -> Effects {
    Effects::Open {
        moves: situations
            .iter()
            .map(|situation| {
                (
                    todo(*situation),
                    Move {
                        bound: Bound::AtLeast {
                            level: Level::new(0.5).expect("in [0, 1]"),
                        },
                        likelihood: Likelihood::CERTAIN,
                    },
                )
            })
            .collect(),
    }
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 193: the context of a todo is the entries in force of the todo and
    /// of each todo above it, where the todos above a todo are the groups that
    /// name it and the situations that its effects move, in each candidate of
    /// a conflict. An entry on a group reaches exactly the todos below it,
    /// at the length of the shortest way up, nearest first and in id order at
    /// one distance, and a retired entry reaches none.
    #[test]
    fn an_entry_reaches_exactly_the_todos_below_it(world in a_world()) {
        let mut p = Prodrome::new();
        let mut day = 0;
        let mut next_day = || {
            day += 1;
            at(day % 27 + 1)
        };
        // The entries in force of each todo, from the last write to each entry.
        let mut expected_entries: Vec<BTreeMap<Hash, (EntryKind, String, EntryState)>> = Vec::new();
        for index in 0..WORLD {
            let id = todo(index).as_str().to_owned();
            let members = named(world.members[index], index);
            if !members.is_empty() {
                let edges = members.iter().map(|member| Edge::to(todo(*member))).collect();
                let group = Group::new(ALL_OF, edges).expect("valid");
                p.write(&[], TodoEvent::SpecRevised(prodrome::event::SpecRevised {
                    todo: todo(index),
                    at: next_day(),
                    actor: prodrome::event::Actor::new("ada").expect("valid"),
                    spec: group.term().clone(),
                    note: String::new(),
                }));
            }
            let (first, second) = world.moves[index];
            let mut write_moves = |mask: u8| {
                let event: Event = mk_effects_revised(&id, next_day(), "ada", open(&named(mask, index)), "")
                    .expect("valid");
                p.write(&[], event);
            };
            write_moves(first);
            if let Some(second) = second {
                write_moves(second);
            }
            let mut last = None;
            let mut by_entry = BTreeMap::new();
            for text in &world.entries[index] {
                let revision = revised(&id, next_day(), "ada", *text, "");
                by_entry.insert(
                    revision.entry.id,
                    (revision.entry.kind, revision.entry.words.as_str().to_owned(), revision.state),
                );
                let deps: Vec<&Hash> = last.iter().collect();
                last = Some(p.write(&deps, TodoEvent::EntryRevised(revision)));
            }
            expected_entries.push(by_entry);
        }
        let at_read = at(28);
        let state = fold(&p.nodes());
        let prodrome = state.prodromes().values().next().expect("one genesis");
        let specs = prodrome::fold::specs(prodrome, instant_of(at_read), &Everything);
        let home = prodrome::fpl::Prodrome::Legacy;
        let groups = Groups::of(
            &prodrome::fpl::Stores::new(),
            specs.iter().filter_map(|(id, terms)| Some(((home.clone(), id.clone()), terms.first()?))),
        );

        for from in 0..WORLD {
            // The shortest way up, by relaxing each edge until no distance falls.
            let mut distance: BTreeMap<usize, usize> = BTreeMap::from([(from, 0)]);
            loop {
                let mut changed = false;
                for below in 0..WORLD {
                    let Some(&here) = distance.get(&below) else { continue };
                    let (first, second) = world.moves[below];
                    let situations = named(first, below).into_iter().chain(named(second.unwrap_or(0), below));
                    let groups_above = (0..WORLD).filter(|group| named(world.members[*group], *group).contains(&below));
                    for above in situations.chain(groups_above) {
                        if distance.get(&above).is_none_or(|known| *known > here + 1) {
                            distance.insert(above, here + 1);
                            changed = true;
                        }
                    }
                }
                if !changed {
                    break;
                }
            }
            let mut expected: Vec<(usize, TodoId, Hash, &'static str, String)> = distance
                .iter()
                .flat_map(|(holder, distance)| {
                    expected_entries[*holder]
                        .iter()
                        .filter(|(_, (_, _, state))| *state == EntryState::InForce)
                        .map(move |(id, (kind, words, _))| {
                            (*distance, todo(*holder), *id, kind.as_str(), words.clone())
                        })
                })
                .collect();
            expected.sort();
            let got = context(&groups, &home, prodrome, &todo(from), instant_of(at_read), &Everything);
            prop_assert!(
                got.windows(2).all(|pair| (pair[0].0, &pair[0].1) <= (pair[1].0, &pair[1].1)),
                "nearest first, and in id order at one distance: {:?}", got
            );
            let mut got: Vec<_> = got
                .into_iter()
                .map(|(distance, holder, entry)| (distance, holder, entry.id, entry.kind.as_str(), entry.words.as_str().to_owned()))
                .collect();
            got.sort();
            prop_assert_eq!(got, expected, "the context of t{}", from);
        }
    }
}
