//! Law 131: the check of arriving objects (`Dag::would_find`) finds, of
//! each arriving object, what `verify` finds of it once the DAG holds it,
//! for every kind that the check covers, and it refuses exactly the
//! arrivals that leave a parent missing.
//!
//! A drawn history holds objects of every shape that a rule of `verify`
//! reads: several geneses, changes that name any object as their genesis
//! and any objects as their deps, events dated in any order, signatures
//! that verify and signatures that do not, keys, measurements of an inflationary
//! level that can fall, and citations whose checked references name any
//! object or a name that no object has. Each object is named by the hash
//! of its print, as in a store. The history is cut in two: the DAG holds
//! the objects before the cut, and the objects after it arrive.
//!
//! Law 134 (`group.rs`) draws its histories and its groups here too.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::change::mk_change;
use prodrome::dag::{Dag, Finding, Group};
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{parse_event, seal_hash, Actor, Envelope, Hash};
use prodrome::genesis::mk_genesis;
use prodrome::policy::Untrusted;
use prodrome::sign::{KeyAdded, Secret};
use proptest::prelude::*;

use crate::common::cases::cases;

/// Measurements of a probe's level, which never falls, and citations
/// whose `sources` must name measurements.
const PROBES: &str = "Schema(key='probe', events=(\
Event(name='Cited', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='sources', type=List(item=Reference(to='Measured'))))), \
Event(name='Measured', fields=(Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='level', type=Integer())))), \
registers=(Register(name='level', order=Total(least=0), inflationary=True, \
writes=(Write(event='Measured', field='level'),)),))";

pub(crate) fn probes() -> Declaration {
    Declaration::admit(PROBES).expect("the schema of probes is lawful")
}

/// What one drawn object is. A pick selects an earlier object by its
/// place, modulo the number of objects drawn before it.
#[derive(Debug, Clone)]
pub(crate) enum Drawn {
    /// A genesis with the nonce of this number.
    Genesis(u8),
    /// A change: its event, the pick of its genesis (a genesis held, or
    /// any object), and the picks of its deps.
    Change {
        event: Said,
        genesis: Pick,
        deps: Vec<usize>,
    },
    /// A signature of the object picked, which verifies or does not.
    Signed { object: usize, forged: bool },
    /// The key of `ada`, added to the prodrome of the genesis picked, so
    /// that `verify` finds her events that no signature proves.
    Key(usize),
}

/// Which object a change names as its genesis.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Pick {
    /// The genesis of this place among the geneses drawn before.
    Genesis(usize),
    /// The object of this place among all the objects drawn before.
    Any(usize),
}

/// The event of a change: who writes it, about which probe, and when.
#[derive(Debug, Clone)]
pub(crate) struct Said {
    probe: u8,
    minute: u8,
    actor: &'static str,
    says: Says,
}

#[derive(Debug, Clone)]
pub(crate) enum Says {
    Measured(u8),
    /// The picks of the sources, and whether the citation also names a
    /// name that no object has.
    Cited(Vec<usize>, bool),
}

fn a_said() -> impl Strategy<Value = Said> {
    let says = prop_oneof![
        (0u8..4).prop_map(Says::Measured),
        (prop::collection::vec(0usize..64, 0..3), any::<bool>())
            .prop_map(|(picks, nowhere)| Says::Cited(picks, nowhere)),
    ];
    (0u8..2, 0u8..20, prop_oneof![Just("ada"), Just("bob")], says).prop_map(
        |(probe, minute, actor, says)| Said {
            probe,
            minute,
            actor,
            says,
        },
    )
}

fn a_drawn() -> impl Strategy<Value = Drawn> {
    let pick = prop_oneof![
        3 => (0usize..64).prop_map(Pick::Genesis),
        1 => (0usize..64).prop_map(Pick::Any),
    ];
    prop_oneof![
        1 => (0u8..3).prop_map(Drawn::Genesis),
        6 => (a_said(), pick, prop::collection::vec(0usize..64, 0..4))
            .prop_map(|(event, genesis, deps)| Drawn::Change { event, genesis, deps }),
        1 => (0usize..64, any::<bool>())
            .prop_map(|(object, forged)| Drawn::Signed { object, forged }),
        1 => (0usize..64).prop_map(Drawn::Key),
    ]
}

/// A history drawn, the place of its cut, and the places of the objects
/// before the cut that arrive again.
pub(crate) type Draw = (Vec<Drawn>, usize, Vec<usize>);

pub(crate) fn a_draw() -> impl Strategy<Value = Draw> {
    (
        prop::collection::vec(a_drawn(), 1..16),
        0usize..64,
        prop::collection::vec(0usize..64, 0..3),
    )
}

/// A name that no object has.
fn nowhere() -> Hash {
    Hash::new("0".repeat(63) + "1").expect("64 hex digits")
}

/// The event of `said`, whose citations pick among `names`.
fn event(schema: &Declaration, said: &Said, names: &[Hash]) -> Declared {
    let fields = match &said.says {
        Says::Measured(level) => format!("level={level}"),
        Says::Cited(picks, far) => {
            let mut sources: BTreeSet<Hash> =
                picks.iter().map(|pick| names[pick % names.len()]).collect();
            if *far {
                sources.insert(nowhere());
            }
            let listed: String = sources.iter().map(|name| format!("'{name}', ")).collect();
            format!("sources=({listed})")
        }
    };
    let constructor = match said.says {
        Says::Measured(_) => "Measured",
        Says::Cited(..) => "Cited",
    };
    parse_event::<Declared>(
        schema,
        &format!(
            "{constructor}(probe='p{}', at=datetime(2026, 10, 1, 12, {}, 0), actor='{}', {fields})",
            said.probe, said.minute, said.actor
        ),
    )
    .expect("a drawn event parses")
}

/// The objects of `drawn`, in the order drawn, each once, each resting
/// only on objects before it.
fn realise(schema: &Declaration, drawn: &[Drawn]) -> Vec<(Hash, Envelope<Declared>)> {
    let secret = Secret::new(&"ab".repeat(32)).expect("a seed");
    let first = Envelope::Genesis(mk_genesis("probes", &"00".repeat(16)).expect("a genesis"));
    let mut objects = vec![(seal_hash(&first), first)];
    let mut geneses = vec![objects[0].0];
    for draw in drawn {
        let names: Vec<Hash> = objects.iter().map(|(name, _)| *name).collect();
        let pick = |at: usize| names[at % names.len()];
        let object = match draw {
            Drawn::Genesis(nonce) => Envelope::Genesis(
                mk_genesis("probes", &format!("{nonce:02x}").repeat(16)).expect("a genesis"),
            ),
            Drawn::Change {
                event: said,
                genesis,
                deps,
            } => {
                let genesis = match genesis {
                    Pick::Genesis(at) => geneses[at % geneses.len()],
                    Pick::Any(at) => pick(*at),
                };
                let deps: BTreeSet<Hash> = deps.iter().map(|&at| pick(at)).collect();
                let event = event(schema, said, &names);
                Envelope::Change(
                    mk_change(genesis, deps.into_iter().collect(), event).expect("distinct deps"),
                )
            }
            Drawn::Signed { object, forged } => {
                let signed = pick(*object);
                let signature = if *forged {
                    let mut other = secret.sign(&objects[0].0);
                    other.object = signed;
                    other
                } else {
                    secret.sign(&signed)
                };
                Envelope::Signed(signature)
            }
            Drawn::Key(genesis) => Envelope::KeyAdded(KeyAdded {
                genesis: geneses[genesis % geneses.len()],
                actor: Actor::new("ada").expect("an actor"),
                key: secret.public(),
            }),
        };
        let name = seal_hash(&object);
        if !names.contains(&name) {
            if matches!(object, Envelope::Genesis(_)) {
                geneses.push(name);
            }
            objects.push((name, object));
        }
    }
    objects
}

/// The policy of the laws: `bob`'s events are not the host's own word, so
/// they can be dated before what they rest on.
pub(crate) fn policy() -> Untrusted {
    Untrusted::of([Actor::new("bob").expect("an actor")])
}

/// Findings as a sorted list of their debug prints: the laws compare them
/// as multisets.
fn sorted(findings: impl IntoIterator<Item = Finding>) -> Vec<String> {
    let mut printed: Vec<String> = findings.into_iter().map(|f| format!("{f:?}")).collect();
    printed.sort();
    printed
}

/// The objects of a history in the order drawn, the place of its cut, and
/// the objects that arrive.
pub(crate) type Cut = (
    Vec<(Hash, Envelope<Declared>)>,
    usize,
    BTreeMap<Hash, Envelope<Declared>>,
);

/// The history of `draw`, cut: the objects after the cut arrive, with the
/// objects before the cut that arrive again.
pub(crate) fn cut(schema: &Declaration, (drawn, at, again): &Draw) -> Cut {
    let objects = realise(schema, drawn);
    let at = 1 + at % objects.len();
    let mut arriving: BTreeMap<Hash, Envelope<Declared>> = objects[at..].iter().cloned().collect();
    arriving.extend(again.iter().map(|pick| objects[pick % at].clone()));
    (objects, at, arriving)
}

proptest! {
    #![proptest_config(cases(256))]

    /// Law 131: of the objects that arrive and that the history does not
    /// hold, the check finds exactly what `verify` finds of the history
    /// with them added, of every kind but `unsigned`.
    #[test]
    fn the_check_of_arrivals_is_verify_of_the_union(draw in a_draw()) {
        let schema = probes();
        let (objects, at, arriving) = cut(&schema, &draw);
        let history: Dag<Declared> = objects[..at].iter().cloned().collect();
        let union: Dag<Declared> = objects.iter().cloned().collect();
        let new: BTreeSet<&Hash> = objects[at..].iter().map(|(name, _)| name).collect();
        let expected = union.verify(&policy()).into_iter().filter(|finding| {
            !matches!(finding, Finding::Unsigned { .. })
                && finding.object().is_some_and(|name| new.contains(name))
        });
        let found = history.would_find(&arriving, &policy());
        prop_assert!(found.is_ok(), "{found:?}");
        prop_assert_eq!(sorted(found.into_iter().flatten()), sorted(expected));
    }

    /// Law 131: where an object that the arriving objects rest on does not
    /// arrive, the check refuses exactly when an arriving object rests on
    /// it, directly or through other arriving objects: when `verify` of the
    /// history with the arrivals added finds a parent missing.
    #[test]
    fn the_check_refuses_an_arrival_whose_parent_is_missing(
        draw in a_draw(),
        dropped in 0usize..64,
    ) {
        let schema = probes();
        let (objects, at, mut arriving) = cut(&schema, &draw);
        let history: Dag<Declared> = objects[..at].iter().cloned().collect();
        if at < objects.len() {
            arriving.remove(&objects[at + dropped % (objects.len() - at)].0);
        }
        let union: Dag<Declared> = history
            .objects()
            .iter()
            .chain(&arriving)
            .map(|(name, object)| (*name, object.clone()))
            .collect();
        let broken = union
            .verify(&policy())
            .iter()
            .any(|finding| matches!(finding, Finding::Broken { .. }));
        prop_assert_eq!(history.would_find(&arriving, &policy()).is_err(), broken);
    }

    /// Law 40: `verify` reads `dated` and `below` over the history, so its
    /// findings of these two kinds are those of the history alone, whatever
    /// objects are missing and whatever groups are incomplete.
    #[test]
    fn the_history_rules_read_the_interior(
        draw in a_draw(),
        dropped in prop::collection::btree_set(0usize..16, 0..4),
        groups in prop::collection::vec(prop::collection::vec(0usize..16, 2..4), 0..3),
    ) {
        let schema = probes();
        let objects = realise(&schema, &draw.0);
        let mut held: Dag<Declared> = objects
            .iter()
            .enumerate()
            .filter(|(place, _)| !dropped.contains(place))
            .map(|(_, object)| object.clone())
            .collect();
        held.hold_groups(
            groups
                .iter()
                .filter_map(|picks| {
                    let members = picks.iter().map(|pick| objects[pick % objects.len()].0);
                    Group::new(members.collect()).ok()
                })
                .collect(),
        );
        let history: Dag<Declared> = held
            .interior()
            .objects()
            .iter()
            .map(|(name, object)| (*name, object.clone()))
            .collect();
        let of_history = |dag: &Dag<Declared>| {
            sorted(dag.verify(&policy()).into_iter().filter(|finding| {
                matches!(finding, Finding::Dated { .. } | Finding::Below { .. })
            }))
        };
        prop_assert_eq!(of_history(&held), of_history(&history));
    }
}
