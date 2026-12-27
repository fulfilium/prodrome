//! Two holders of one store that exchange letters (SPEC §3, "An
//! exchange"; laws 269 to 275, 279 to 281 and 285).
//!
//! Each holder has objects of one drawn history: most of what a drawn
//! object rests on, sometimes with a hole, and a husk in place of some of
//! the letters that have a sealed part. A script of steps writes, sends,
//! loses, repeats and reorders letters, starts a program again, and empties
//! a store. Each holder can refuse some of the objects that arrive.
//!
//! A holder begins when its transport connects or it writes, and it answers
//! after each letter that it hears.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::{read_text, Dag};
use prodrome::event::{canonical_envelope, seal_hash, Envelope, Hash};
use prodrome::exchange::{Letter, Peer, Place, Report, SignedReport};
use prodrome::sign::{PublicKey, Secret, Signature, Signed, Unsigned};
use prodrome::store::{sync, HuskObject, MemoryStore, Replica, Sender};
use proptest::prelude::*;

use crate::husk::letter::{Letter as Said, LetterVocabulary};
use crate::husk::{a_draft, events, Draft};

/// A print under each name, of a whole or a husk.
type Held = BTreeMap<Hash, String>;

/// Which objects of a history one holder has, a bit for each object.
#[derive(Debug, Clone, Copy)]
struct Masks {
    /// It holds each of these objects and all that it rests on.
    seeds: u16,
    /// But not these, so that what rests on one of them waits.
    holes: u16,
    /// It holds the husk of each of these that has a sealed part.
    husks: u16,
}

fn a_masks() -> impl Strategy<Value = Masks> {
    let holes =
        prop_oneof![3 => Just(0), 1 => any::<(u16, u16, u16)>().prop_map(|(a, b, c)| a & b & c)];
    let husks = prop_oneof![1 => Just(0), 1 => any::<u16>()];
    (any::<u16>(), holes, husks).prop_map(|(seeds, holes, husks)| Masks {
        seeds,
        holes,
        husks,
    })
}

/// A genesis and up to ten changes, each resting on the earlier objects
/// that its bits name.
fn a_history() -> impl Strategy<Value = Vec<(Hash, Envelope<Said>)>> {
    prop::collection::vec((a_draft(), any::<u16>()), 1..11).prop_map(|drawn| {
        let (drafts, under): (Vec<Draft>, Vec<u16>) = drawn.into_iter().unzip();
        let genesis = Envelope::Genesis(
            prodrome::genesis::mk_genesis("letters", &"ab".repeat(16)).expect("a genesis"),
        );
        let start = seal_hash(&genesis);
        let mut objects = vec![(start, genesis)];
        for (event, under) in events(&drafts).into_iter().zip(under) {
            let deps: BTreeSet<Hash> = objects
                .iter()
                .enumerate()
                .filter(|(at, _)| under >> at & 1 == 1)
                .map(|(_, (name, _))| *name)
                .collect();
            let deps = if deps.is_empty() {
                [start].into()
            } else {
                deps
            };
            let change = Envelope::Change(prodrome::change::Change {
                genesis: start,
                deps: deps.into_iter().collect(),
                event: std::sync::Arc::new(event),
            });
            objects.push((seal_hash(&change), change));
        }
        objects
    })
}

/// The history of `held`: an object that rests on a missing one waits.
fn open(held: &Held) -> Dag<Said> {
    let prints = held.iter();
    let prints = prints.map(|(name, text)| (*name, Ok(text.clone().into_bytes())));
    Dag::from_prints(&LetterVocabulary, prints, Sender::Keeper).interior()
}

fn share(objects: &[(Hash, Envelope<Said>)], masks: Masks) -> Held {
    let bit = |mask: u16, at: usize| mask >> at & 1 == 1;
    let whole: Dag<Said> = objects.iter().cloned().collect();
    let seeds = objects.iter().enumerate();
    let seeds = seeds.filter(|(at, _)| bit(masks.seeds, *at));
    let held = whole.closure(seeds.map(|(_, (name, _))| *name));
    objects
        .iter()
        .enumerate()
        .filter(|(at, (name, _))| held.contains(name) && !bit(masks.holes, *at))
        .map(|(at, (name, object))| {
            let husk = match object {
                Envelope::Change(change) if bit(masks.husks, at) => HuskObject::of(change),
                _ => None,
            };
            let text = husk.map_or_else(|| canonical_envelope(object), |husk| husk.print());
            (*name, text)
        })
        .collect()
}

/// The prints of the objects that `held` can send.
fn sendable(held: &Held) -> Held {
    let dag = open(held);
    let names = dag.lack(&BTreeSet::new()).expect("reads").objects;
    names.into_iter().map(|n| (*n, held[n].clone())).collect()
}

/// `side` with what it takes of `more`: a name that it has keeps its print.
fn joined(side: &Holder, more: Held) -> Held {
    let mut all = more;
    all.retain(|name, _| !side.refused.contains(name));
    all.extend(side.held.clone());
    all
}

/// What each of two holders has once each took all that the other can send.
/// An object that arrives can complete an object that waited, so the join
/// is taken until it adds nothing.
fn settled(sides: &[Holder; 2]) -> [Held; 2] {
    let [mut a, mut b] = sides.clone();
    loop {
        let next = [joined(&a, sendable(&b.held)), joined(&b, sendable(&a.held))];
        if [a.held.len(), b.held.len()] == [next[0].len(), next[1].len()] {
            return next;
        }
        [a.held, b.held] = next;
    }
}

/// The names that a holder refuses: none, some, or each one.
fn a_refusal() -> impl Strategy<Value = u16> {
    prop_oneof![
        3 => Just(0),
        1 => Just(1),
        1 => (any::<u16>(), any::<u16>()).prop_map(|(a, b)| a & b),
        1 => any::<u16>(),
        1 => Just(u16::MAX),
    ]
}

/// The bytes that a limit needs beside the refused objects: the prints of
/// the objects that one of the two refuses, and of all that rests on them,
/// and one print more. It is 0 where nobody refuses.
fn room(objects: &[(Hash, Envelope<Said>)], sides: &[Holder; 2]) -> usize {
    let whole: Dag<Said> = objects.iter().cloned().collect();
    let refused = |name: &Hash| sides.iter().any(|side| side.refused.contains(name));
    let bytes = |object: &Envelope<Said>| canonical_envelope(object).len();
    let above = objects
        .iter()
        .filter(|(name, _)| whole.closure([*name]).iter().any(refused));
    let above: usize = above.map(|(_, object)| bytes(object)).sum();
    let largest = objects.iter().map(|(_, object)| bytes(object)).max();
    if above == 0 {
        0
    } else {
        above + largest.unwrap_or(0)
    }
}

/// Gives the print of each object of `held`.
fn print_in(held: &Held) -> impl Fn(&Hash) -> Option<Vec<u8>> + '_ {
    |name| Some(held.get(name)?.clone().into_bytes())
}

fn run_name(life: u8) -> Hash {
    Hash::of_bytes(&[life])
}

/// One holder: its prints, what it knows of the other, and the names that it
/// refuses. Its device keeps the names of `peer`.
#[derive(Debug, Clone)]
struct Holder {
    /// The number of its present run, which names the run. The two holders can
    /// have equal names, because each reader keeps the runs of one writer.
    life: u8,
    held: Held,
    peer: Peer,
    refused: BTreeSet<Hash>,
}

impl Holder {
    fn new(held: Held) -> Holder {
        Holder {
            life: 0,
            held,
            peer: Peer::new(run_name(0), []),
            refused: BTreeSet::new(),
        }
    }

    /// The next run of this holder, whose device kept `held` and `names`.
    fn again(&self, held: Held, names: BTreeSet<Hash>) -> Holder {
        let life = self.life + 1;
        Holder {
            life,
            held,
            peer: Peer::new(run_name(life), names),
            refused: self.refused.clone(),
        }
    }

    /// The next run of this holder, whose device kept nothing.
    fn wiped(&self) -> Holder {
        self.again(Held::new(), BTreeSet::new())
    }

    /// This holder, which refuses the objects that `mask` names.
    fn refusing(self, objects: &[(Hash, Envelope<Said>)], mask: u16) -> Holder {
        let refused = objects.iter().enumerate();
        let refused = refused.filter(|(at, _)| mask >> at & 1 == 1);
        let refused = refused.map(|(_, (name, _))| *name).collect();
        Holder { refused, ..self }
    }

    /// The letter that goes when the transport connects or the holder wrote.
    fn begin(&mut self, limit: usize) -> Letter {
        let print_of = print_in(&self.held);
        let letter = self.peer.begin(&open(&self.held), print_of, limit);
        letter.expect("a set of objects has a causal order")
    }

    /// The letter that goes after one of the run `to` was heard.
    fn answer(&mut self, to: Hash, limit: usize) -> Option<Letter> {
        let print_of = print_in(&self.held);
        let letter = self.peer.answer(to, &open(&self.held), print_of, limit);
        letter.expect("a set of objects has a causal order")
    }

    fn owes(&self) -> bool {
        let owes = self.peer.owes(&open(&self.held));
        owes.expect("a set of objects has a causal order")
    }

    fn take(&mut self, prints: &[String]) {
        for text in prints {
            let (name, read) = read_text::<Said>(&LetterVocabulary, text.as_bytes());
            read.expect("a letter carries the prints of objects");
            if !self.refused.contains(&name) {
                self.held.entry(name).or_insert_with(|| text.clone());
            }
        }
    }

    fn hear(&mut self, letter: Letter) {
        self.take(&letter.prints);
        self.peer.hear(letter.report);
    }

    fn reached(&self) -> BTreeSet<Hash> {
        let dag = open(&self.held);
        let reached = self.peer.reached(&dag).expect("reads");
        reached.iter().copied().collect()
    }
}

/// One step of a script. `who` is a holder: 0 or 1.
#[derive(Debug, Clone)]
enum Step {
    /// `who` begins, and its letter goes on its way.
    Begin { who: usize, limit: usize },
    /// One letter on its way to `who` arrives, whatever was sent before it.
    /// It can arrive again. The answer to it goes on its way.
    Arrive {
        who: usize,
        which: prop::sample::Index,
    },
    /// One letter on its way to `who` is lost.
    Lose {
        who: usize,
        which: prop::sample::Index,
    },
    /// `who` gets one object of the history from elsewhere, as when it
    /// writes, with all that the object rests on.
    Write {
        who: usize,
        which: prop::sample::Index,
    },
    /// The program of `who` starts again with what its device kept.
    Restart { who: usize },
    /// `who` loses its store and all that it knew.
    Wipe { who: usize },
}

fn a_limit() -> impl Strategy<Value = usize> {
    prop_oneof![Just(0), 100..1500_usize, Just(usize::MAX)]
}

fn a_script() -> impl Strategy<Value = Vec<Step>> {
    let index = any::<prop::sample::Index>;
    let step = prop_oneof![
        6 => (0..2_usize, a_limit()).prop_map(|(who, limit)| Step::Begin { who, limit }),
        6 => (0..2_usize, index()).prop_map(|(who, which)| Step::Arrive { who, which }),
        2 => (0..2_usize, index()).prop_map(|(who, which)| Step::Lose { who, which }),
        2 => (0..2_usize, index()).prop_map(|(who, which)| Step::Write { who, which }),
        1 => (0..2_usize).prop_map(|who| Step::Restart { who }),
        1 => (0..2_usize).prop_map(|who| Step::Wipe { who }),
    ];
    prop::collection::vec(step, 0..24)
}

/// Runs `script`, and asks `each` about a holder before and after each
/// letter that it hears. The answer is the letters still on their way, each
/// with its reader.
fn run(
    objects: &[(Hash, Envelope<Said>)],
    sides: &mut [Holder; 2],
    script: &[Step],
    mut each: impl FnMut(&Holder, &Letter, &Holder) -> Result<(), TestCaseError>,
) -> Result<Vec<(usize, Letter)>, TestCaseError> {
    let whole: Dag<Said> = objects.iter().cloned().collect();
    let mut mail: [Vec<Letter>; 2] = Default::default();
    for step in script {
        match step {
            Step::Begin { who, limit } => mail[1 - who].push(sides[*who].begin(*limit)),
            Step::Arrive { who, which } if !mail[*who].is_empty() => {
                let letter = which.get(&mail[*who]).clone();
                let before = sides[*who].clone();
                sides[*who].hear(letter.clone());
                each(&before, &letter, &sides[*who])?;
                // One print in each answer makes the exchange long.
                let from = letter.report.place().run;
                mail[1 - who].extend(sides[*who].answer(from, 0));
            }
            Step::Lose { who, which } if !mail[*who].is_empty() => {
                let which = which.index(mail[*who].len());
                mail[*who].remove(which);
            }
            Step::Arrive { .. } | Step::Lose { .. } => {}
            Step::Write { who, which } => {
                for name in whole.closure([which.get(objects).0]) {
                    let object = whole.get(&name).expect("a closed set");
                    let held = sides[*who].held.entry(name);
                    held.or_insert_with(|| canonical_envelope(object));
                }
            }
            Step::Restart { who } => {
                let side = &sides[*who];
                sides[*who] = side.again(side.held.clone(), side.peer.names().clone());
            }
            Step::Wipe { who } => sides[*who] = sides[*who].wiped(),
        }
    }
    let [to_ada, to_bo] = mail;
    let to = |who| move |letter| (who, letter);
    Ok((to_ada.into_iter().map(to(0)))
        .chain(to_bo.into_iter().map(to(1)))
        .collect())
}

/// Each letter of `mail` arrives and is answered, and so is each answer: how
/// many answers went. `order` draws, for each arrival, which letter arrives
/// and whether it arrives again later. At most 12 letters do.
///
/// Law 280 is checked here, for a history of `size` objects and for each pair
/// of a holder and a run that it answers: after the last letter that begins
/// has arrived, the holder sends at most `2 * size + 1` answers to the run,
/// and at most `size + 1` of these after the last new text has arrived.
fn deliver(
    size: usize,
    sides: &mut [Holder; 2],
    mut mail: Vec<(usize, Letter)>,
    order: &[(u8, bool)],
    limits: [usize; 2],
) -> Result<usize, TestCaseError> {
    let (mut all, mut again) = (0, 12);
    // The answers by the holder that sends them and the run that it answers.
    let mut since_begin = BTreeMap::<(usize, Hash), usize>::new();
    let mut since_text = BTreeMap::<(usize, Hash), usize>::new();
    let mut order = order.iter().cycle();
    while !mail.is_empty() {
        let (pick, repeats) = *order.next().expect("an order is not empty");
        let at = usize::from(pick) % mail.len();
        let (to, letter) = if repeats && again > 0 {
            again -= 1;
            mail[at].clone()
        } else {
            mail.remove(at)
        };
        let had = sides[to].held.len();
        if let Report::Begin { .. } = letter.report {
            since_begin.clear();
            since_text.clear();
        }
        let from = letter.report.place().run;
        sides[to].hear(letter);
        if sides[to].held.len() > had {
            since_text.clear();
        }
        if let Some(letter) = sides[to].answer(from, limits[to]) {
            all += 1;
            let answers = since_begin.entry((to, from)).or_default();
            *answers += 1;
            prop_assert!(*answers <= 2 * size + 1, "{} answers to a run", answers);
            let without = since_text.entry((to, from)).or_default();
            *without += 1;
            prop_assert!(*without <= size + 1, "{} without a text", without);
            mail.push((1 - to, letter));
        }
    }
    Ok(all)
}

/// `who` begins, and each letter arrives once and is answered: how many
/// letters went.
fn connect(
    size: usize,
    sides: &mut [Holder; 2],
    who: usize,
    limit: usize,
) -> Result<usize, TestCaseError> {
    let mail = vec![(1 - who, sides[who].begin(limit))];
    let letters = 1 + deliver(size, sides, mail, &[(0, false)], [limit; 2])?;
    // The letters alternate. After its first answer, each holder answers only
    // where its set grew, or the part of it that it knows the other to hold.
    // The two sets grow at most `size` times together, and each known part at
    // most `size` times. The letter that begins and the first answer of each
    // holder add three.
    prop_assert!(letters <= 3 * size + 3, "{} letters", letters);
    Ok(letters)
}

/// The orders in which letters arrive: mostly the oldest first.
fn an_order() -> impl Strategy<Value = Vec<(u8, bool)>> {
    let pick = prop_oneof![2 => Just(0_u8), 1 => any::<u8>()];
    prop::collection::vec((pick, any::<bool>()), 1..12)
}

/// The two holders of `masks`, each of which refuses what its mask names.
fn holders(
    objects: &[(Hash, Envelope<Said>)],
    masks: [Masks; 2],
    refused: [u16; 2],
) -> [Holder; 2] {
    let [a, b] = masks.map(|masks| Holder::new(share(objects, masks)));
    [
        a.refusing(objects, refused[0]),
        b.refusing(objects, refused[1]),
    ]
}

fn names(held: &Held) -> BTreeSet<Hash> {
    held.keys().copied().collect()
}

/// A name for each bit of `mask`: the object of the history at that place,
/// or a name of no object where the history is shorter.
fn named(objects: &[(Hash, Envelope<Said>)], mask: u16) -> BTreeSet<Hash> {
    (0..16_u8)
        .filter(|at| mask >> at & 1 == 1)
        .map(|at| {
            let object = objects.get(usize::from(at));
            object.map_or_else(|| Hash::of_bytes(&[at]), |(name, _)| *name)
        })
        .collect()
}

/// One way that a [`Peer`] learns names, after it is made.
#[derive(Debug, Clone, Copy)]
enum Learned {
    Began { both: u16, more: u16 },
    Answered { both: u16, more: u16 },
    Extended(u16),
}

fn a_learned() -> impl Strategy<Value = Vec<Learned>> {
    let one = prop_oneof![
        2 => any::<(u16, u16)>().prop_map(|(both, more)| Learned::Began { both, more }),
        2 => any::<(u16, u16)>().prop_map(|(both, more)| Learned::Answered { both, more }),
        1 => any::<u16>().prop_map(Learned::Extended),
    ];
    prop::collection::vec(one, 0..8)
}

/// A peer made with `first` that then learns `script`, and the union of all
/// the names that it was given.
fn learn(
    objects: &[(Hash, Envelope<Said>)],
    first: u16,
    script: &[Learned],
) -> (Peer, BTreeSet<Hash>) {
    let mut given = named(objects, first);
    let mut peer = Peer::new(run_name(0), given.clone());
    for (at, &step) in (1..).zip(script) {
        let place = Place {
            run: run_name(0),
            at,
        };
        match step {
            Learned::Began { both, more } => {
                let [both, more] = [both, more].map(|mask| named(objects, mask));
                given.extend(both.iter().chain(&more));
                peer.hear(Report::Begin {
                    place,
                    heard: BTreeMap::new(),
                    both,
                    more,
                });
            }
            Learned::Answered { both, more } => {
                let [both, more] = [both, more].map(|mask| named(objects, mask));
                given.extend(both.iter().chain(&more));
                peer.hear(Report::Answer {
                    place,
                    heard: Place { at: 0, ..place },
                    both,
                    more,
                });
            }
            Learned::Extended(mask) => {
                let added = named(objects, mask);
                given.extend(&added);
                peer.extend(added);
            }
        }
    }
    (peer, given)
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 269: after any script, once letters arrive again and either holder
    /// begins, the answers end, whatever each one refuses. Each holder then
    /// has what it had and all that it takes of what the other
    /// can send. This holds for any limit that has room for the refused
    /// objects, and also when the two begin at the same moment.
    #[test]
    fn law_269_letters_that_arrive_again_join_the_two_sets(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        refused in [a_refusal(), a_refusal()],
        script in a_script(),
        limit in a_limit(),
        who in 0..2_usize,
    ) {
        let mut sides = holders(&objects, [a, b], refused);
        let limit = limit.saturating_add(room(&objects, &sides));
        run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        let want = settled(&sides);
        let mut both = sides.clone();
        connect(objects.len(), &mut sides, who, limit)?;
        prop_assert_eq!(&sides[0].held, &want[0]);
        prop_assert_eq!(&sides[1].held, &want[1]);

        let begun = vec![(1, both[0].begin(limit)), (0, both[1].begin(limit))];
        deliver(objects.len(), &mut both, begun, &[(0, false)], [limit; 2])?;
        prop_assert_eq!(&both[0].held, &want[0]);
        prop_assert_eq!(&both[1].held, &want[1]);
    }

    /// Law 270: two holders of one whole set end after two letters, and the
    /// second letter has no object. This holds for two empty sets also.
    #[test]
    fn law_270_two_that_want_nothing_end(objects in a_history(), masks in a_masks()) {
        let held = share(&objects, Masks { husks: 0, holes: 0, ..masks });
        let mut sides = [held.clone(), held].map(Holder::new);
        let first = sides[0].begin(usize::MAX);
        sides[1].hear(first);
        let second = sides[1].answer(run_name(0), usize::MAX).expect("one that begins gets an answer");
        prop_assert!(second.prints.is_empty());
        sides[0].hear(second);
        prop_assert_eq!(sides[0].answer(run_name(0), usize::MAX), None);
        prop_assert!(!sides[0].owes());
    }

    /// Law 271: what is reached only grows with the letters, and it is the
    /// same when a letter's objects arrive before its report or after it.
    /// To hear a letter twice, with no answer between, is to hear it once.
    #[test]
    fn law_271_what_is_reached_only_grows(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        script in a_script(),
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        run(&objects, &mut sides, &script, |before, letter, after| {
            prop_assert!(before.reached().is_subset(&after.reached()));

            let mut report_first = before.clone();
            report_first.peer.hear(letter.report.clone());
            report_first.take(&letter.prints);
            prop_assert_eq!(report_first.reached(), after.reached());

            let mut twice = after.clone();
            twice.hear(letter.clone());
            prop_assert_eq!(&twice.held, &after.held);
            prop_assert_eq!(&twice.peer, &after.peer);

            // The names that another program of this holder heard add up.
            let mut beside = before.clone();
            beside.peer.extend(after.peer.names().clone());
            beside.take(&letter.prints);
            prop_assert_eq!(beside.reached(), after.reached());

            // The device's names give the same marks after a restart.
            let again = after.again(after.held.clone(), after.peer.names().clone());
            prop_assert_eq!(again.reached(), after.reached());
            Ok(())
        })?;
    }

    /// Law 271: the names of a peer are the union of the names that it was
    /// made with, that were added to it, and that its reports stated.
    #[test]
    fn law_271_the_names_are_the_union_of_all_that_was_given(
        objects in a_history(),
        first in any::<u16>(),
        script in a_learned(),
    ) {
        let (peer, given) = learn(&objects, first, &script);
        prop_assert_eq!(peer.names(), &given);
    }

    /// Law 271: a peer made with the names of another reaches what that one
    /// reaches. The two are equal where the first heard no report.
    #[test]
    fn law_271_the_names_make_the_peer_again(
        objects in a_history(),
        mine in a_masks(),
        first in any::<u16>(),
        script in a_learned(),
    ) {
        let (peer, _) = learn(&objects, first, &script);
        let again = Peer::new(run_name(0), peer.names().clone());
        prop_assert_eq!(again.names(), peer.names());

        let dag = open(&share(&objects, mine));
        let reached = |peer: &Peer| -> BTreeSet<Hash> {
            peer.reached(&dag).expect("reads").iter().copied().collect()
        };
        prop_assert_eq!(reached(&again), reached(&peer));
        if script.iter().all(|step| matches!(step, Learned::Extended(_))) {
            prop_assert_eq!(&again, &peer);
        }
    }

    /// Law 285: reports that a holder hears one after another, with no letter
    /// of its own between, give one state in any order. They are letters of
    /// several runs that were on their way.
    #[test]
    fn law_285_the_order_of_arrival_says_nothing(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        script in a_script(),
        keys in prop::collection::vec(any::<u8>(), 24),
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        let mail = run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        for (who, side) in sides.iter().enumerate() {
            let to_it = mail.iter().filter(|(to, _)| *to == who);
            let reports: Vec<&Report> = to_it.map(|(_, letter)| &letter.report).collect();
            let mut other: Vec<_> = keys.iter().cycle().zip(reports.clone()).collect();
            other.sort_by_key(|(key, _)| **key);
            let mut peers = [side.peer.clone(), side.peer.clone()];
            reports.into_iter().for_each(|report| peers[0].hear(report.clone()));
            other.into_iter().for_each(|(_, report)| peers[1].hear(report.clone()));
            prop_assert_eq!(&peers[0], &peers[1]);
        }
    }

    /// Law 272: a holder that lost its store gets again what the other can
    /// send, and what the other knows as reached stays.
    #[test]
    fn law_272_a_lost_store_is_sent_again(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
        who in 0..2_usize,
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        connect(objects.len(), &mut sides, 0, limit)?;
        let reached = sides[0].reached();
        sides[1] = sides[1].wiped();
        connect(objects.len(), &mut sides, who, limit)?;
        prop_assert_eq!(names(&sides[1].held), names(&sendable(&sides[0].held)));
        prop_assert!(reached.is_subset(&sides[0].reached()));
    }

    /// Law 272: a letter from before the loss of a store does not hide the
    /// loss, although it arrives after the first letter of the next run.
    #[test]
    fn law_272_an_old_letter_hides_no_loss(objects in a_history(), limit in a_limit()) {
        let whole = share(&objects, Masks { seeds: u16::MAX, holes: 0, husks: 0 });
        let mut sides = [whole.clone(), whole.clone()].map(Holder::new);
        let old = sides[0].begin(limit);
        sides[0] = sides[0].wiped();
        let new = sides[0].begin(limit);
        deliver(objects.len(), &mut sides, vec![(1, new), (1, old)], &[(0, false)], [limit; 2])?;
        prop_assert_eq!(&sides[0].held, &whole);
    }

    /// Law 273: a signed report opens for its reader alone, and gives the key
    /// that signed it: a report with another key or other names opens for
    /// nobody. So a letter by a third writer changes no other `Peer`. A letter
    /// reads back from its print.
    #[test]
    fn law_273_a_report_opens_for_its_reader_and_names_its_writer(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        swap in any::<bool>(),
    ) {
        let [ada, bo, third] =
            ["1", "2", "3"].map(|seed| Secret::new(&seed.repeat(64)).expect("a seed"));
        let [ada_key, bo_key, third_key] = [&ada, &bo, &third].map(Secret::public);
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        let letter = if swap {
            let letter = sides[1].begin(usize::MAX);
            sides[0].hear(letter);
            sides[0].answer(run_name(0), usize::MAX)
        } else {
            Some(sides[0].begin(usize::MAX))
        };
        let Some(letter) = letter else {
            return Ok(());
        };
        let report = letter.report.clone();
        let sent = letter.clone().sign(&ada, &bo_key);
        let read = Letter::<SignedReport>::parse(&sent.print()).expect("a letter");
        prop_assert_eq!(&read, &sent);
        prop_assert!(Letter::<Report>::parse(&sent.print()).is_err());
        let opens = |letter: &Letter<SignedReport>, reader: &PublicKey| {
            letter.report.clone().open(reader).ok()
        };
        prop_assert_eq!(opens(&read, &bo_key), Some((ada_key.clone(), report.clone())));
        prop_assert_eq!(opens(&read, &third_key), None);
        prop_assert_eq!(opens(&read, &ada_key), None);
        let by_third = letter.sign(&third, &bo_key);
        prop_assert_eq!(opens(&by_third, &bo_key), Some((third_key.clone(), report.clone())));
        // A third writer who states the key of ada.
        let stated = |key: &PublicKey| format!("key='{key}'");
        let forged = by_third.print().replacen(&stated(&third_key), &stated(&ada_key), 1);
        prop_assert!(forged != by_third.print());
        let forged = Letter::<SignedReport>::parse(&forged).expect("a letter");
        prop_assert_eq!(opens(&forged, &bo_key), None);

        // The signature of this report under another report: the lists
        // change places, or the word changes, with what each word states as
        // heard.
        let (swapped, reworded) = match report.clone() {
            Report::Begin { place, heard, both, more } => (
                Report::Begin { place, heard, both: more.clone(), more: both.clone() },
                Report::Answer { place, heard: place, both, more },
            ),
            Report::Answer { place, heard, both, more } => (
                Report::Answer { place, heard, both: more.clone(), more: both.clone() },
                Report::Begin { place, heard: [(heard.run, heard.at)].into(), both, more },
            ),
        };
        let inner = |report: &Report| {
            let text = Letter { report: report.clone(), prints: vec![] }.print();
            let start = "Letter(report=".len();
            text[start..text.rfind(", prints=").expect("prints")].to_owned()
        };
        for other in [swapped, reworded] {
            if other != report {
                let changed = sent.print().replacen(&inner(&report), &inner(&other), 1);
                let changed = Letter::<SignedReport>::parse(&changed).expect("a letter");
                prop_assert_eq!(opens(&changed, &bo_key), None);
            }
        }
    }

    /// Law 275: a signature under one word verifies under no other word: an
    /// object, a report and the bytes of an application, also where the
    /// bytes are those that the signature of an object or a report covers.
    #[test]
    fn law_275_a_signature_under_one_word_verifies_under_no_other(
        objects in a_history(),
        masks in a_masks(),
        bytes in prop::collection::vec(any::<u8>(), 0..80),
    ) {
        let [ada, bo] = ["1", "2"].map(|seed| Secret::new(&seed.repeat(64)).expect("a seed"));
        let (key, reader) = (ada.public(), bo.public());
        let letter = Holder::new(share(&objects, masks)).begin(0);
        let letter = letter.sign(&ada, &reader).print();
        // The signature of the letter's report, and the same letter with
        // another signature in its place.
        let start = letter.find("signature='").expect("a signature") + "signature='".len();
        let of_report = Signature::new(&letter[start..start + 128]).expect("a signature");
        let opens = |signature: &Signature| {
            let text = format!("{}{signature}{}", &letter[..start], &letter[start + 128..]);
            let letter = Letter::<SignedReport>::parse(&text).expect("a letter");
            letter.report.open(&reader).is_ok()
        };
        let object = objects[0].0;
        let of_object = ada.sign(&object);
        let signs_object = |signature: &Signature| {
            Signed { signature: signature.clone(), ..of_object.clone() }.verifies()
        };
        prop_assert!(opens(&of_report));
        prop_assert!(of_object.verifies());
        prop_assert!(!opens(&of_object.signature));
        prop_assert!(!signs_object(&of_report));

        let from = letter.find("report=Begin(").expect("a report") + "report=".len();
        let report = &letter[from..letter.find(", key=").expect("a key")];
        for bytes in [
            bytes,
            object.to_hex().into_bytes(),
            format!("prodrome object {object}").into_bytes(),
            format!("prodrome report {reader} {report}").into_bytes(),
        ] {
            let of_bytes = ada.sign_bytes(&bytes);
            prop_assert!(key.verifies(&bytes, &of_bytes));
            prop_assert!(!opens(&of_bytes));
            prop_assert!(!signs_object(&of_bytes));
            prop_assert!(!key.verifies(&bytes, &of_report));
            prop_assert!(!key.verifies(&bytes, &of_object.signature));
        }
    }

    /// Law 286: an unsigned print that a key completes is the print that
    /// signing with that key gives, for a letter and for an object. It reads
    /// back from its three texts, and only where it says an object or a
    /// report.
    #[test]
    fn law_286_an_unsigned_print_that_a_key_completes_is_the_signed_print(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
        other in ".{0,40}",
    ) {
        let [ada, bo] = ["1", "2"].map(|seed| Secret::new(&seed.repeat(64)).expect("a seed"));
        let (key, reader) = (ada.public(), bo.public());
        let reads_back = |unsigned: &Unsigned| {
            Unsigned::new(unsigned.says(), unsigned.before(), unsigned.after()).ok()
        };

        // A letter that begins an exchange, and a letter that answers it.
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        let begin = sides[1].begin(limit);
        sides[0].hear(begin.clone());
        let answer = sides[0].answer(run_name(0), limit);
        for letter in [Some(begin), answer].into_iter().flatten() {
            let sent = letter.clone().sign(&ada, &reader).print();
            let unsigned = letter.unsigned(key.clone(), &reader);
            prop_assert_eq!(ada.complete(&unsigned), sent);
            prop_assert_eq!(reads_back(&unsigned), Some(unsigned));
        }

        for (name, _) in &objects {
            let signed = ada.sign(name);
            let unsigned = Signed::unsigned(*name, key.clone());
            let print = canonical_envelope::<Said>(&Envelope::Signed(signed.clone()));
            prop_assert_eq!(ada.complete(&unsigned), print.clone());
            prop_assert_eq!(unsigned.with(&signed.signature), print);
            prop_assert_eq!(reads_back(&unsigned), Some(unsigned));
        }

        for says in [other.clone(), format!("prodrome bytes {other}")] {
            let refused = !(says.starts_with("prodrome object ")
                || says.starts_with("prodrome report "));
            prop_assert_eq!(Unsigned::new(says, "", "").is_err(), refused);
        }
    }

    /// Law 274: a text is an object exactly when it is the canonical print
    /// of one, and its name is the hash of the text. A set read from texts
    /// is the set of the objects among them, in any order.
    #[test]
    fn law_274_a_strangers_text_is_read_in_its_one_form(
        objects in a_history(),
        comma in any::<prop::sample::Index>(),
        noise in ".{0,40}",
    ) {
        let mut texts = vec![noise];
        for (name, object) in &objects {
            let print = canonical_envelope(object);
            let (read_as, read) = read_text::<Said>(&LetterVocabulary, print.as_bytes());
            prop_assert_eq!(read_as, *name);
            prop_assert_eq!(&read.expect("an object"), object);

            let commas: Vec<usize> = print.match_indices(", ").map(|(at, _)| at + 1).collect();
            let at = *comma.get(&commas);
            for other in [
                format!("{} {}", &print[..at], &print[at..]),
                format!("# a comment\n{print}"),
                format!("{print}\n"),
            ] {
                let (read_as, read) = read_text::<Said>(&LetterVocabulary, other.as_bytes());
                prop_assert_eq!(read_as, Hash::of_bytes(other.as_bytes()));
                prop_assert!(read.is_err(), "{}", other);
                texts.push(other);
            }
            texts.push(print);
        }
        texts.reverse();
        let read = Dag::<Said>::from_texts(&LetterVocabulary, texts);
        let whole: Dag<Said> = objects.iter().cloned().collect();
        prop_assert_eq!(read.objects(), whole.objects());
        // The DAG prints each object back in that form.
        for (name, object) in &objects {
            prop_assert_eq!(read.print(name), Some(canonical_envelope(object).into_bytes()));
        }
    }

    /// Law 269 between two clones: the exchange gives each clone the set
    /// that `sync` in both directions gives it.
    #[test]
    fn law_269_two_clones_exchange_as_they_sync(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
    ) {
        let [a, b] = [a, b].map(|masks| share(&objects, Masks { husks: 0, holes: 0, ..masks }));
        let clone_of = |held: &Held| {
            let clone = MemoryStore::<Said>::default();
            clone.receive(names(held), &print_in(held), Sender::Stranger).expect("a closed set");
            clone
        };
        let clones = [clone_of(&a), clone_of(&b)];
        sync(&clones[0], &clones[1], Sender::Stranger).expect("syncs");
        sync(&clones[1], &clones[0], Sender::Stranger).expect("syncs");
        let mut sides = [a, b].map(Holder::new);
        connect(objects.len(), &mut sides, 0, limit)?;
        for (side, clone) in sides.iter().zip(&clones) {
            let synced = clone.held().expect("reads").dag;
            let exchanged = open(&side.held);
            prop_assert_eq!(exchanged.objects(), synced.objects());
        }
    }

    /// Law 279: a letter that is lost is sent again when the other holder
    /// begins. The writer of the lost letter begins nothing.
    #[test]
    fn law_279_a_lost_letter_goes_again_when_the_other_begins(
        objects in a_history(),
        written in any::<prop::sample::Index>(),
        a in a_masks(),
    ) {
        let held = share(&objects, Masks { husks: 0, holes: 0, ..a });
        let mut sides = [held.clone(), held].map(Holder::new);
        connect(objects.len(), &mut sides, 1, usize::MAX)?;
        let whole = share(&objects, Masks { seeds: 1 << written.index(objects.len()), holes: 0, husks: 0 });
        sides[0].held.extend(whole);
        let lost = sides[0].begin(usize::MAX);
        connect(objects.len(), &mut sides, 1, usize::MAX)?;
        prop_assert_eq!(&sides[1].held, &sides[0].held);
        for text in &lost.prints {
            prop_assert!(sides[1].held.values().any(|held| held == text));
        }
    }

    /// Law 279: letters can be lost, repeated and late while both write, start
    /// again and lose their stores. Once no more letters are lost and one
    /// holder begins, or both at one moment, each has what it had and all that
    /// it takes of what the other can send. The older letters arrive in any
    /// order among the new ones, some of them twice.
    ///
    /// An older letter can carry an object that its writer lost since. Its
    /// arrival is like a write by its reader, which can be after the last
    /// letter that begins. Each holder that then owes begins once more.
    #[test]
    fn law_279_one_that_begins_gets_what_is_owed(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        refused in [a_refusal(), a_refusal()],
        script in a_script(),
        limits in [a_limit(), a_limit()],
        who in prop::collection::vec(0..2_usize, 1..5),
        order in an_order(),
    ) {
        let mut sides = holders(&objects, [a, b], refused);
        let limits = limits.map(|limit| limit.saturating_add(room(&objects, &sides)));
        let mut mail = run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        // What each gets without the letters on their way, and with them.
        let held = settled(&sides);
        let mut given = sides.clone();
        mail.iter().for_each(|(to, letter)| given[*to].take(&letter.prints));
        let want = settled(&given);
        mail.extend(who.into_iter().map(|who| (1 - who, sides[who].begin(limits[who]))));
        deliver(objects.len(), &mut sides, mail, &order, limits)?;
        if want != held {
            for who in [0, 1] {
                if sides[who].owes() {
                    connect(objects.len(), &mut sides, who, limits[who])?;
                }
            }
        }
        prop_assert_eq!(&sides[0].held, &want[0]);
        prop_assert_eq!(&sides[1].held, &want[1]);
    }

    /// Law 279: a last answer that is lost goes again when the other holder
    /// begins, although it is equal to the answer that its writer sent last.
    #[test]
    fn law_279_a_lost_answer_goes_again_when_the_other_begins(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
    ) {
        let mut sides = holders(&objects, [a, b], [0, 0]);
        let want = settled(&sides);
        // Ada begins, and each answer of bo is lost.
        for _ in 0..3 {
            let begun = sides[0].begin(limit);
            sides[1].hear(begun);
            let lost = sides[1].answer(run_name(0), limit);
            prop_assert!(lost.is_some());
        }
        connect(objects.len(), &mut sides, 0, limit)?;
        prop_assert_eq!(&sides[0].held, &want[0]);
        prop_assert_eq!(&sides[1].held, &want[1]);
    }

    /// Law 279: where neither holder refuses an object, one that still owes
    /// after the exchange begins once, and then neither owes, whatever they
    /// sent and lost before. So a program that begins when its clock runs and
    /// it owes a letter stops.
    #[test]
    fn law_279_one_more_letter_that_begins_ends_what_is_owed(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        script in a_script(),
        limit in a_limit(),
        order in an_order(),
        who in 0..2_usize,
    ) {
        let mut sides = holders(&objects, [a, b], [0, 0]);
        let mail = run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        deliver(objects.len(), &mut sides, mail, &order, [limit; 2])?;
        connect(objects.len(), &mut sides, who, limit)?;
        for who in [0, 1] {
            if sides[who].owes() {
                connect(objects.len(), &mut sides, who, limit)?;
            }
        }
        prop_assert!(!sides[0].owes() && !sides[1].owes());
    }

    /// Law 280: the answers end, however many letters are on their way,
    /// whatever each holder refuses, for any limits and also after the loss
    /// of a store. `deliver` checks the two bounds.
    #[test]
    fn law_280_the_answers_end(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        refused in [a_refusal(), a_refusal()],
        script in a_script(),
        limits in [a_limit(), a_limit()],
        who in prop::collection::vec(0..2_usize, 1..5),
        order in an_order(),
    ) {
        let mut sides = holders(&objects, [a, b], refused);
        let mut mail = run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        mail.extend(who.into_iter().map(|who| (1 - who, sides[who].begin(limits[who]))));
        deliver(objects.len(), &mut sides, mail, &order, limits)?;
    }

    /// Law 281: the word of a report is no longer than the word `Report` of
    /// the older form, and a letter of that form is refused with the word.
    #[test]
    fn law_281_the_word_of_a_letter_costs_no_byte(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
    ) {
        let mut sides = holders(&objects, [a, b], [0, 0]);
        let begin = sides[0].begin(usize::MAX);
        sides[1].hear(begin.clone());
        for letter in [Some(begin), sides[1].answer(run_name(0), usize::MAX)].into_iter().flatten() {
            let text = letter.print();
            prop_assert_eq!(Letter::<Report>::parse(&text).expect("a letter"), letter);
            let old = ["Begin(", "Answer("]
                .iter()
                .find_map(|word| text.strip_prefix(&format!("Letter(report={word}")))
                .map(|rest| format!("Letter(report=Report({rest}"))
                .expect("one of the two words");
            prop_assert!(text.len() <= old.len());
            let refusal = Letter::<Report>::parse(&old).expect_err("no letter").to_string();
            prop_assert!(refusal.contains("unknown constructor \"Report\""), "{}", refusal);
        }
    }
}
