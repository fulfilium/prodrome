//! Law 133: a term that a register of a declared schema holds is a node's
//! function in the set of stores (SPEC §6, "The price of a declared
//! entity"), through the path that makes a todo's spec one. Law-tested over
//! generated stores of aims, whose terms name aims of their own store, of a
//! second store, and of a store that no set holds: the member of each store
//! holds each aim's term; the walk, `lacks` and the loops read the
//! references of the terms as a graph of nodes; a set that fetches the
//! second store steps into it where it lacked it; and a store at a schema
//! whose registers hold no term adds no edge. Law 34 holds for the price of
//! a declared entity.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::declared::{Declaration, Declared};
use prodrome::event::{canonical_envelope, parse_event, seal_hash, Envelope};
use prodrome::fold;
use prodrome::fpl::{
    self, instant_of, lacks, link, loop_path, mk_absent, parse_term, print_term, steps, Env, First,
    Instant, Lack, Library, Member, Node, Prodrome, Standing, Stores,
};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::policy::Everything;
use prodrome::store::{sync, MemoryStore, Replica, Sender};
use prodrome::term::Term;
use proptest::prelude::*;

use crate::common::draw::a_draw;
use crate::declared_term::AIMS;
use crate::schema_laws::{historied, least};

/// Notes of an application: `Noted` holds a text, which a register reads,
/// and a term, which no register reads. No register of the schema holds a
/// term.
const NOTES: &str = "Schema(key='aim', events=(\
Event(name='Noted', fields=(Field(name='aim', type=Text()), Field(name='at', type=Instant()), \
Field(name='actor', type=Text()), Field(name='note', type=Text()), \
Field(name='term', type=Term()))),), \
registers=(Register(name='note', order=Discrete(), inflationary=False, \
writes=(Write(event='Noted', field='note'),)),))";

/// The name of a store that no set of this file holds.
fn nowhere() -> String {
    "0f".repeat(32)
}

fn schema(text: &str) -> Declaration {
    Declaration::admit(text).unwrap_or_else(|why| panic!("a lawful schema: {why}"))
}

/// A store in memory at `schema` that holds one genesis, begun with
/// `nonce`, and its prodrome.
fn begun(schema: &Declaration, nonce: &str) -> (MemoryStore<Declared>, Prodrome) {
    let genesis: Envelope<Declared> =
        Envelope::Genesis(mk_genesis("aims", &nonce.repeat(16)).expect("a genesis"));
    let print = canonical_envelope(&genesis).into_bytes();
    let name = seal_hash(&genesis);
    let store = MemoryStore::at(schema.clone());
    store
        .receive(
            [name.clone()].into(),
            &|_| Some(print.clone()),
            Sender::Stranger,
        )
        .expect("begins");
    (store, Prodrome::Genesis(name))
}

/// The genesis of `prodrome`, as a `RefIn` names its store.
fn genesis(prodrome: &Prodrome) -> String {
    match prodrome {
        Prodrome::Genesis(genesis) => genesis.to_hex(),
        Prodrome::Legacy => panic!("each store of this file has a genesis"),
    }
}

/// The instant of every event of this file, and of every reading.
fn day(day: u32) -> Datetime {
    Datetime::new(2026, 10, day, 12, 0, 0, 0).expect("a real instant")
}

fn when(at: Datetime) -> Instant {
    instant_of(at)
}

/// The member of `prodrome` in the set of stores of `store`, as a reader
/// folds it at `at` ([`fold::stores`]). A store that holds only its genesis
/// gives no member, and it reads as the empty member, as
/// `view::stores_with` reads it.
fn member(store: &MemoryStore<Declared>, prodrome: &Prodrome, at: Datetime) -> Member {
    let held = store.held().expect("holds");
    let stores = fold::stores(&held.folded, &Library::new(), when(at), &Everything)
        .expect("each function builds");
    stores.member(prodrome).cloned().unwrap_or_default()
}

/// The set of `members`, each by its prodrome.
fn set(members: &[(&Prodrome, &Member)]) -> Stores {
    members
        .iter()
        .fold(Stores::new(), |stores, (prodrome, member)| {
            stores.with((*prodrome).clone(), (*member).clone())
        })
}

/// A reference of a term in a generated store: to an aim of the store
/// itself (`Ref`), to an aim of the other store (`RefIn`), or to an aim of
/// a store that no set holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Leaf {
    Flat(u8),
    Home(u8),
    Away(u8),
    Nowhere,
}

/// What an aim holds: one term, written by `Aimed`, or a list of terms,
/// written by `Weighed`. Each term is `Least` over its leaves, or its one
/// leaf.
#[derive(Debug, Clone)]
enum Aim {
    Aimed(Vec<Leaf>),
    Weighed(Vec<Vec<Leaf>>),
}

/// Two stores of aims: the keys of the home store are `a0` to `a4`, and
/// its terms also name `a5` and `a6`, which it never holds; the keys of the
/// other store are `b0` to `b2`, and its terms also name `b3`.
#[derive(Debug, Clone)]
struct Pair {
    home: BTreeMap<u8, Aim>,
    away: BTreeMap<u8, Aim>,
    notes: BTreeMap<u8, Vec<Leaf>>,
}

fn a_leaf(home: u8, away: u8) -> impl Strategy<Value = Leaf> {
    prop_oneof![
        (0u8..3).prop_map(Leaf::Flat),
        (0..home).prop_map(Leaf::Home),
        (0..away).prop_map(Leaf::Away),
        Just(Leaf::Nowhere),
    ]
}

fn a_term(home: u8, away: u8) -> impl Strategy<Value = Vec<Leaf>> {
    prop::collection::vec(a_leaf(home, away), 1..4)
}

fn an_aim(home: u8, away: u8) -> impl Strategy<Value = Aim> {
    prop_oneof![
        3 => a_term(home, away).prop_map(Aim::Aimed),
        1 => prop::collection::vec(a_term(home, away), 0..3).prop_map(Aim::Weighed),
    ]
}

fn a_pair() -> impl Strategy<Value = Pair> {
    (
        prop::collection::btree_map(0u8..5, an_aim(7, 4), 1..6),
        prop::collection::btree_map(0u8..3, an_aim(4, 7), 0..4),
        prop::collection::btree_map(0u8..3, a_term(7, 4), 0..3),
    )
        .prop_map(|(home, away, notes)| Pair { home, away, notes })
}

/// The names of a store's keys and of the other store, as a term of the
/// store writes them.
struct Names<'a> {
    own: &'a str,
    other: &'a str,
    other_store: String,
}

impl Names<'_> {
    fn leaf(&self, leaf: Leaf) -> String {
        match leaf {
            Leaf::Flat(v) => format!("Flat(value={:?})", 0.25 * f64::from(v + 1)),
            Leaf::Home(k) => format!("Ref(todo='{}{k}')", self.own),
            Leaf::Away(k) => format!(
                "RefIn(store='{}', entity='{}{k}')",
                self.other_store, self.other
            ),
            Leaf::Nowhere => format!("RefIn(store='{}', entity='c')", nowhere()),
        }
    }

    fn term(&self, leaves: &[Leaf]) -> String {
        match leaves {
            [one] => self.leaf(*one),
            many => format!(
                "Least(terms=({}))",
                many.iter()
                    .map(|leaf| self.leaf(*leaf))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }

    /// The text of the event that writes `aim` to the key `own{k}`.
    fn event(&self, k: u8, aim: &Aim, at: &str) -> String {
        let head = format!("aim='{}{k}', at={at}, actor='ada'", self.own);
        match aim {
            Aim::Aimed(leaves) => format!("Aimed({head}, term={})", self.term(leaves)),
            Aim::Weighed(terms) => {
                let printed: Vec<String> = terms.iter().map(|t| self.term(t)).collect();
                let list = match printed.as_slice() {
                    [one] => format!("{one},"),
                    many => many.join(", "),
                };
                format!("Weighed({head}, terms=({list}))")
            }
        }
    }

    /// The function that a reader reads for `aim`: its term, or `Least`
    /// over the distinct terms of its list in the order of their prints,
    /// and `Absent` for an empty list.
    fn function(&self, aim: &Aim) -> Term {
        let parsed = |leaves: &[Leaf]| parse_term(&self.term(leaves)).expect("a term");
        match aim {
            Aim::Aimed(leaves) => parsed(leaves),
            Aim::Weighed(terms) => {
                let set: BTreeMap<String, Term> = terms
                    .iter()
                    .map(|leaves| {
                        let term = parsed(leaves);
                        (print_term(&term), term)
                    })
                    .collect();
                if set.is_empty() {
                    mk_absent()
                } else {
                    fpl::least_of(set.into_values().collect()).expect("a least")
                }
            }
        }
    }
}

/// The text of a datetime literal of `day(1)`.
const AT: &str = "datetime(2026, 10, 1, 12, 0, 0)";

/// The three stores of a pair, written, and their prodromes.
struct Written {
    home: (MemoryStore<Declared>, Prodrome),
    away: (MemoryStore<Declared>, Prodrome),
    notes: (MemoryStore<Declared>, Prodrome),
}

fn written(pair: &Pair) -> Written {
    let aims = schema(AIMS);
    let home = begun(&aims, "ef");
    let away = begun(&aims, "cd");
    let notes = begun(&schema(NOTES), "ab");
    let home_names = Names {
        own: "a",
        other: "b",
        other_store: genesis(&away.1),
    };
    let away_names = Names {
        own: "b",
        other: "a",
        other_store: genesis(&home.1),
    };
    for (names, store, aims_of) in [
        (&home_names, &home.0, &pair.home),
        (&away_names, &away.0, &pair.away),
    ] {
        for (k, aim) in aims_of {
            let text = names.event(*k, aim, AT);
            let event = parse_event::<Declared>(store.schema(), &text)
                .unwrap_or_else(|why| panic!("{text}: {why}"));
            store.append(event).expect("written");
        }
    }
    for (k, leaves) in &pair.notes {
        let text = format!(
            "Noted(aim='n{k}', at={AT}, actor='ada', note='a note', term={})",
            home_names.term(leaves)
        );
        let event = parse_event::<Declared>(notes.0.schema(), &text)
            .unwrap_or_else(|why| panic!("{text}: {why}"));
        notes.0.append(event).expect("written");
    }
    Written { home, away, notes }
}

/// What the walk of SPEC §7.2 reads in a set of stores, computed from the
/// leaves alone: the oracle of law 133.
struct Graph {
    /// Each held node, with the leaves of every term of its function.
    nodes: BTreeMap<Node, Vec<Leaf>>,
    /// Each store of the set, by its prodrome, with the prefix of its keys
    /// and the prodrome of the store that its `Away` leaves name.
    stores: BTreeMap<Prodrome, (&'static str, &'static str, Prodrome)>,
}

/// Where a leaf of a term of a node of `home` leads.
enum Target {
    Node(Node),
    Unheld(Node),
    Lack(Lack),
    None,
}

impl Graph {
    fn target(&self, home: &Prodrome, leaf: Leaf) -> Target {
        let (own, other, other_store) = &self.stores[home];
        let node = |prodrome: &Prodrome, key: String| Node::new(prodrome.clone(), key);
        match leaf {
            Leaf::Flat(_) => Target::None,
            Leaf::Home(k) => {
                let to = node(home, format!("{own}{k}"));
                if self.nodes.contains_key(&to) {
                    Target::Node(to)
                } else {
                    Target::Unheld(to)
                }
            }
            Leaf::Away(k) => {
                let entity = format!("{other}{k}");
                let to = node(other_store, entity.clone());
                if self.nodes.contains_key(&to) {
                    Target::Node(to)
                } else if self.stores.contains_key(other_store) {
                    Target::Lack(Lack::Entity(to))
                } else {
                    Target::Lack(Lack::Store {
                        store: genesis(other_store),
                        entity,
                    })
                }
            }
            Leaf::Nowhere => Target::Lack(Lack::Store {
                store: nowhere(),
                entity: "c".to_owned(),
            }),
        }
    }

    fn targets(&self, node: &Node) -> Vec<Target> {
        self.nodes[node]
            .iter()
            .map(|leaf| self.target(&node.prodrome, *leaf))
            .collect()
    }

    /// The held nodes that `from` reads, through any number of steps.
    fn reached(&self, from: &Node) -> BTreeSet<Node> {
        let mut seen = BTreeSet::new();
        let mut next = vec![from.clone()];
        while let Some(node) = next.pop() {
            for target in self.targets(&node) {
                if let Target::Node(to) = target {
                    if seen.insert(to.clone()) {
                        next.push(to);
                    }
                }
            }
        }
        seen
    }

    fn on_loop(&self, node: &Node) -> bool {
        self.reached(node).contains(node)
    }

    /// The nodes that the walk of `from` enters: `from`, and each node that
    /// it reaches through nodes on no loop, which is on no loop itself.
    fn entered(&self, from: &Node) -> Vec<Node> {
        let mut entered = vec![from.clone()];
        let mut next = vec![from.clone()];
        while let Some(node) = next.pop() {
            for target in self.targets(&node) {
                if let Target::Node(to) = target {
                    if !self.on_loop(&to) && !entered.contains(&to) {
                        entered.push(to.clone());
                        next.push(to);
                    }
                }
            }
        }
        entered
    }

    /// The lacks and the unheld nodes that the walk of `from` meets.
    fn met(&self, from: &Node) -> (BTreeSet<Lack>, BTreeSet<Node>) {
        let mut lacked = BTreeSet::new();
        let mut unheld = BTreeSet::new();
        for node in self.entered(from) {
            for target in self.targets(&node) {
                match target {
                    Target::Lack(lack) => {
                        lacked.insert(lack);
                    }
                    Target::Unheld(to) => {
                        unheld.insert(to);
                    }
                    Target::Node(_) | Target::None => {}
                }
            }
        }
        (lacked, unheld)
    }
}

/// The leaves of every term that `aim` holds.
fn leaves(aim: &Aim) -> Vec<Leaf> {
    match aim {
        Aim::Aimed(leaves) => leaves.clone(),
        Aim::Weighed(terms) => terms.iter().flatten().copied().collect(),
    }
}

/// Law 133 over the set `stores`, which holds the stores of `graph`: each
/// node's loop, link and lacks at the instant of the writes are what the
/// oracle reads from the leaves.
fn walks(stores: &Stores, graph: &Graph) -> Result<(), TestCaseError> {
    let at = when(day(1));
    for node in graph.nodes.keys() {
        let on_loop = graph.on_loop(node);
        prop_assert_eq!(loop_path(stores, node, at).is_some(), on_loop, "{}", node);
        let (lacked, unheld) = graph.met(node);
        let found: BTreeSet<Lack> = lacks(stores, node, at).into_iter().collect();
        prop_assert_eq!(&found, &lacked, "the lacks of {}", node);
        match link(node, stores).at(at) {
            Standing::OnLoop => prop_assert!(on_loop, "{} is on no loop", node),
            Standing::Unknown(unknown) => {
                prop_assert!(!on_loop, "{} is on a loop", node);
                prop_assert_eq!(&unknown.nodes, &unheld, "{}", node);
            }
            Standing::Term(_) => {
                prop_assert!(!on_loop && unheld.is_empty(), "{} links", node);
            }
        }
    }
    Ok(())
}

/// An aim whose terms hold no reference.
fn a_closed_aim() -> impl Strategy<Value = Aim> {
    let term = || prop::collection::vec((0u8..3).prop_map(Leaf::Flat), 1..4);
    prop_oneof![
        3 => term().prop_map(Aim::Aimed),
        1 => prop::collection::vec(term(), 0..3).prop_map(Aim::Weighed),
    ]
}

/// A declared event of the schema of aims for the law 34 draws: one of two
/// aims, at one of three instants, a term or a list of terms with no
/// reference, so that a draw holds conflicts and moves.
fn an_aim_event() -> impl Strategy<Value = Declared> {
    let names = Names {
        own: "a",
        other: "b",
        other_store: String::new(),
    };
    (0u8..2, 1u32..4, a_closed_aim()).prop_map(move |(k, at, aim)| {
        let at = format!("datetime(2026, 10, {at}, 12, 0, 0)");
        let text = names.event(k, &aim, &at);
        parse_event::<Declared>(&schema(AIMS), &text).unwrap_or_else(|why| panic!("{text}: {why}"))
    })
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 133: the member of a store of aims maps each aim to the term that
    /// its register holds, or `Least` over its list of terms. The walk of each
    /// node, in the set of the home store alone, of both stores, and of both
    /// stores with a store of notes, meets the loops, the nodes that the set
    /// does not hold and the lacks that the references of the terms make,
    /// as a graph: a node is on a loop exactly where its references return
    /// to it; `lacks` names exactly each qualified reference to a store or an
    /// entity that the set does not hold, met by the walk; and the link is
    /// `Unknown` with exactly the nodes that its unqualified references name
    /// and the set does not hold. A set that fetches the other store steps
    /// into it where the home store alone lacked it. The store of notes,
    /// whose registers hold no term, maps each key to `Absent`, and adding it
    /// changes no link, no lack and no loop of the other stores.
    #[test]
    fn a_term_of_a_register_is_a_node_of_the_set(pair in a_pair()) {
        let stores = written(&pair);
        let (home_store, home) = &stores.home;
        let (away_store, away) = &stores.away;
        let (notes_store, notes) = &stores.notes;
        let home_member = member(home_store, home, day(1));
        let away_member = member(away_store, away, day(1));
        let notes_member = member(notes_store, notes, day(1));

        let home_names = Names { own: "a", other: "b", other_store: genesis(away) };
        let away_names = Names { own: "b", other: "a", other_store: genesis(home) };
        for (names, aims, held) in [
            (&home_names, &pair.home, &home_member),
            (&away_names, &pair.away, &away_member),
        ] {
            let expected: BTreeMap<String, Term> = aims
                .iter()
                .map(|(k, aim)| (format!("{}{k}", names.own), names.function(aim)))
                .collect();
            prop_assert_eq!(&held.specs, &expected);
            prop_assert_eq!(&held.env, &Env::new());
        }
        let absent: BTreeMap<String, Term> =
            pair.notes.keys().map(|k| (format!("n{k}"), mk_absent())).collect();
        prop_assert_eq!(&notes_member.specs, &absent);

        let mut graph = Graph {
            nodes: BTreeMap::new(),
            stores: BTreeMap::from([(home.clone(), ("a", "b", away.clone()))]),
        };
        for (k, aim) in &pair.home {
            graph.nodes.insert(Node::new(home.clone(), format!("a{k}")), leaves(aim));
        }
        let alone = set(&[(home, &home_member)]);
        walks(&alone, &graph)?;

        graph.stores.insert(away.clone(), ("b", "a", home.clone()));
        for (k, aim) in &pair.away {
            graph.nodes.insert(Node::new(away.clone(), format!("b{k}")), leaves(aim));
        }
        let both = set(&[(home, &home_member), (away, &away_member)]);
        walks(&both, &graph)?;
        for (k, aim) in &pair.home {
            let node = Node::new(home.clone(), format!("a{k}"));
            let function = &home_member.specs[&node.key];
            let fetched: BTreeSet<Node> = steps(&both, function, home, when(day(1)))
                .into_iter()
                .filter_map(|first| match first {
                    First::Step(step) if step.to.prodrome == *away => Some(step.to),
                    First::Step(_) | First::Lack(_) => None,
                })
                .collect();
            let named: BTreeSet<Node> = leaves(aim)
                .into_iter()
                .filter_map(|leaf| match graph.target(home, leaf) {
                    Target::Node(to) if to.prodrome == *away => Some(to),
                    Target::Node(_) | Target::Unheld(_) | Target::Lack(_) | Target::None => None,
                })
                .collect();
            prop_assert_eq!(fetched, named, "the steps of {} into the fetched store", node);
        }

        let with_notes = set(&[(home, &home_member), (away, &away_member), (notes, &notes_member)]);
        for node in graph.nodes.keys() {
            let at = when(day(1));
            prop_assert_eq!(link(node, &with_notes), link(node, &both), "{}", node);
            prop_assert_eq!(lacks(&with_notes, node, at), lacks(&both, node, at), "{}", node);
        }
        for k in pair.notes.keys() {
            let node = Node::new(notes.clone(), format!("n{k}"));
            let at = when(day(1));
            prop_assert!(steps(&with_notes, &notes_member.specs[&node.key], notes, at).is_empty());
            prop_assert!(lacks(&with_notes, &node, at).is_empty());
            prop_assert!(loop_path(&with_notes, &node, at).is_none());
        }
    }

    /// Law 34, over a declared schema whose registers hold terms: a
    /// reading's price is `Least` over the terms that its candidates price
    /// as, and its moment with nothing first written is its reading.
    #[test]
    fn a_declared_conflict_prices_as_the_least_of_its_candidates(
        draw in a_draw(an_aim_event())
    ) {
        least(&draw)?;
        historied(&draw)?;
    }
}

/// Law 133: a loop through a declared record is a loop as a todo's is. A
/// todo of another store whose spec names an aim, and the aim whose term
/// names the todo, are on a loop, and each reads it at the instant of the
/// aim's term; a later term of the aim that names no todo ends the loop
/// from its instant on, and the todo then reads the aim's new term. Two
/// writers who state two terms of one aim at once give the aim the `Least`
/// of both, so its walk steps to the references of each.
#[test]
fn a_loop_through_a_declared_record_heals_as_a_todos() {
    let aims = schema(AIMS);
    let (store, home) = begun(&aims, "ef");
    let todos = Prodrome::Genesis(prodrome::event::Hash::new("12".repeat(32)).expect("a name"));
    let aimed = |at: u32, term: &str| {
        let text = format!(
            "Aimed(aim='a0', at=datetime(2026, 10, {at}, 12, 0, 0), actor='ada', term={term})"
        );
        parse_event::<Declared>(&aims, &text).unwrap_or_else(|why| panic!("{text}: {why}"))
    };
    store
        .append(aimed(
            1,
            &format!("RefIn(store='{}', entity='t')", genesis(&todos)),
        ))
        .expect("written");
    store.append(aimed(3, "Flat(value=0.5)")).expect("written");
    let todo_member = Member {
        specs: BTreeMap::from([(
            "t".to_owned(),
            parse_term(&format!("RefIn(store='{}', entity='a0')", genesis(&home))).expect("a term"),
        )]),
        env: Env::new(),
    };
    let aim_member = member(&store, &home, day(5));
    let stores = set(&[(&home, &aim_member), (&todos, &todo_member)]);
    let a0 = Node::new(home.clone(), "a0");
    let t = Node::new(todos.clone(), "t");
    for node in [&a0, &t] {
        let path = loop_path(&stores, node, when(day(2))).expect("on a loop on day 2");
        assert_eq!(path.steps.len(), 2, "{path:?}");
        assert_eq!(link(node, &stores).at(when(day(2))), &Standing::OnLoop);
        assert!(loop_path(&stores, node, when(day(4))).is_none(), "{node}");
        let Standing::Term(closed) = link(node, &stores).at(when(day(4))).clone() else {
            panic!("{node} links on day 4");
        };
        assert_eq!(
            fpl::fulfillment(&closed, when(day(4)), &Env::new()),
            Some(0.5)
        );
    }

    let (other, _) = begun(&aims, "ef");
    let theirs =
        "Aimed(aim='a0', at=datetime(2026, 10, 6, 12, 0, 0), actor='bo', term=Ref(todo='a1'))";
    let ours = "Aimed(aim='a0', at=datetime(2026, 10, 6, 12, 0, 0), actor='ada', \
                term=RefIn(store='elsewhere', entity='x'))";
    sync(&store, &other, Sender::Stranger).expect("syncs");
    other
        .append(parse_event::<Declared>(&aims, theirs).expect("parses"))
        .expect("written");
    store
        .append(parse_event::<Declared>(&aims, ours).expect("parses"))
        .expect("written");
    sync(&other, &store, Sender::Stranger).expect("syncs");
    let conflicted = member(&store, &home, day(7));
    let function = &conflicted.specs["a0"];
    let firsts: BTreeSet<String> =
        steps(&set(&[(&home, &conflicted)]), function, &home, when(day(7)))
            .into_iter()
            .map(|first| format!("{first:?}"))
            .collect();
    let expected: BTreeSet<String> = [
        First::Step(fpl::Step {
            to: Node::new(home.clone(), "a1"),
            read: fpl::Read::SameInstant,
        }),
        First::Lack(Lack::Store {
            store: "elsewhere".to_owned(),
            entity: "x".to_owned(),
        }),
    ]
    .iter()
    .map(|first| format!("{first:?}"))
    .collect();
    assert_eq!(firsts, expected, "{}", print_term(function));
}
