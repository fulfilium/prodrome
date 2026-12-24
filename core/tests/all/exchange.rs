//! Two holders of one store that exchange letters (SPEC §3, "An
//! exchange"; laws 269 to 275).
//!
//! Each holder has objects of one drawn history: most of what a drawn
//! object rests on, sometimes with a hole, and a husk in place of some of
//! the letters that have a sealed part. A script of steps writes, sends,
//! loses, repeats and reorders letters, starts a program again, and empties
//! a store. Each holder can refuse some of the objects that arrive.
//!
//! The holders keep the two rules of a caller. When its transport connects,
//! a program sends its letter, owed or not. After it hears, it sends the
//! letter that it owes, except where that letter is the last one it sent.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::{read_text, Dag};
use prodrome::event::{canonical_envelope, seal_hash, Envelope, Hash};
use prodrome::exchange::{Letter, Peer, Report, SignedReport};
use prodrome::sign::{PublicKey, Secret, Signature, Signed};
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

/// One holder: its prints, what it knows of the other, the names that it
/// refuses, and the last letter that its program sent. Its device keeps the
/// names of `peer`.
#[derive(Debug, Clone)]
struct Holder {
    held: Held,
    peer: Peer,
    refused: BTreeSet<Hash>,
    sent: Option<Letter>,
}

impl Holder {
    fn new(held: Held) -> Holder {
        Holder {
            held,
            peer: Peer::new([]),
            refused: BTreeSet::new(),
            sent: None,
        }
    }

    /// This holder, which refuses the objects that `mask` names.
    fn refusing(self, objects: &[(Hash, Envelope<Said>)], mask: u16) -> Holder {
        let refused = objects.iter().enumerate();
        let refused = refused.filter(|(at, _)| mask >> at & 1 == 1);
        let refused = refused.map(|(_, (name, _))| *name).collect();
        Holder { refused, ..self }
    }

    fn print_of(&self, name: &Hash) -> Option<Vec<u8>> {
        Some(self.held.get(name)?.clone().into_bytes())
    }

    fn tell(&self, limit: usize) -> Option<Letter> {
        let letter = (self.peer).tell(&open(&self.held), |name| self.print_of(name), limit);
        letter.expect("a set of objects has a causal order")
    }

    /// The letter as this holder stands, owed or not.
    fn letter(&self, limit: usize) -> Letter {
        let letter = (self.peer).letter(&open(&self.held), |name| self.print_of(name), limit);
        letter.expect("a set of objects has a causal order")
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

    /// The letter that goes when the transport connects.
    fn connect(&mut self, limit: usize) -> Letter {
        self.sent.insert(self.letter(limit)).clone()
    }

    /// The owed letter that goes when the clock of the program ticks.
    fn tick(&mut self, limit: usize) -> Option<Letter> {
        let letter = self.tell(limit)?;
        Some(self.sent.insert(letter).clone())
    }

    /// The letter that goes after one was heard.
    fn answer(&mut self, limit: usize) -> Option<Letter> {
        let letter = self.tell(limit)?;
        if self.sent.as_ref() == Some(&letter) {
            return None;
        }
        Some(self.sent.insert(letter).clone())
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
    /// The letter that `who` owes goes on its way.
    Tell { who: usize, limit: usize },
    /// One letter on its way to `who` arrives, whatever was sent before it.
    /// It can arrive again.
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
        6 => (0..2_usize, a_limit()).prop_map(|(who, limit)| Step::Tell { who, limit }),
        6 => (0..2_usize, index()).prop_map(|(who, which)| Step::Arrive { who, which }),
        2 => (0..2_usize, index()).prop_map(|(who, which)| Step::Lose { who, which }),
        2 => (0..2_usize, index()).prop_map(|(who, which)| Step::Write { who, which }),
        1 => (0..2_usize).prop_map(|who| Step::Restart { who }),
        1 => (0..2_usize).prop_map(|who| Step::Wipe { who }),
    ];
    prop::collection::vec(step, 0..24)
}

/// Runs `script`, and asks `each` about a holder before and after each
/// letter that it hears.
fn run(
    objects: &[(Hash, Envelope<Said>)],
    sides: &mut [Holder; 2],
    script: &[Step],
    mut each: impl FnMut(&Holder, &Letter, &Holder) -> Result<(), TestCaseError>,
) -> Result<(), TestCaseError> {
    let whole: Dag<Said> = objects.iter().cloned().collect();
    let mut mail: [Vec<Letter>; 2] = Default::default();
    for step in script {
        match step {
            Step::Tell { who, limit } => mail[1 - who].extend(sides[*who].tick(*limit)),
            Step::Arrive { who, which } if !mail[*who].is_empty() => {
                let letter = which.get(&mail[*who]).clone();
                let before = sides[*who].clone();
                sides[*who].hear(letter.clone());
                each(&before, &letter, &sides[*who])?;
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
                sides[*who].peer = Peer::new(sides[*who].peer.names().clone());
                sides[*who].sent = None;
            }
            Step::Wipe { who } => {
                let refused = sides[*who].refused.clone();
                sides[*who] = Holder {
                    refused,
                    ..Holder::new(Held::new())
                };
            }
        }
    }
    Ok(())
}

/// `letter` of `from` arrives and is answered, and so on until one of the
/// two sends no answer: how many letters went.
fn answers(
    sides: &mut [Holder; 2],
    from: usize,
    letter: Letter,
    limit: usize,
    most: usize,
) -> Result<usize, TestCaseError> {
    let (mut next, mut to, mut sent) = (Some(letter), 1 - from, 0);
    while let Some(letter) = next {
        prop_assert!(sent < most, "the exchange goes on after {} letters", most);
        sent += 1;
        sides[to].hear(letter);
        next = sides[to].answer(limit);
        to = 1 - to;
    }
    Ok(sent)
}

/// The transport of `who` connects, and each letter is answered.
fn connect(
    sides: &mut [Holder; 2],
    who: usize,
    limit: usize,
    most: usize,
) -> Result<usize, TestCaseError> {
    let letter = sides[who].connect(limit);
    answers(sides, who, letter, limit, most)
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
    Heard { both: u16, more: u16 },
    Extended(u16),
}

fn a_learned() -> impl Strategy<Value = Vec<Learned>> {
    let one = prop_oneof![
        3 => any::<(u16, u16)>().prop_map(|(both, more)| Learned::Heard { both, more }),
        1 => any::<u16>().prop_map(Learned::Extended),
    ];
    prop::collection::vec(one, 0..8)
}

fn a_report(objects: &[(Hash, Envelope<Said>)], both: u16, more: u16) -> Report {
    let [both, more] = [both, more].map(|mask| named(objects, mask));
    Report { both, more }
}

/// A peer made with `first` that then learns `script`, and the union of all
/// the names that it was given.
fn learn(
    objects: &[(Hash, Envelope<Said>)],
    first: u16,
    script: &[Learned],
) -> (Peer, BTreeSet<Hash>) {
    let mut given = named(objects, first);
    let mut peer = Peer::new(given.clone());
    for &step in script {
        match step {
            Learned::Heard { both, more } => {
                let report = a_report(objects, both, more);
                given.extend(report.both.iter().chain(&report.more));
                peer.hear(report);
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

    /// Law 269: after any script, once the transport of each connects and
    /// letters arrive again, the answers end, whatever each one refuses. Each
    /// holder then has what it had and all that it takes of what the other
    /// can send. This holds for any limit that has room for the refused
    /// objects.
    #[test]
    fn law_269_letters_that_arrive_again_join_the_two_sets(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        refused in [a_refusal(), a_refusal()],
        script in a_script(),
        limit in a_limit(),
    ) {
        let mut sides = [(a, refused[0]), (b, refused[1])].map(|(masks, refused)| {
            Holder::new(share(&objects, masks)).refusing(&objects, refused)
        });
        let limit = limit.saturating_add(room(&objects, &sides));
        run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        let want = settled(&sides);
        // Each letter but the first two and the last two adds an object to
        // one holder, or to what the two know that both hold.
        let most = 3 * objects.len() + 4;
        connect(&mut sides, 0, limit, most)?;
        connect(&mut sides, 1, limit, most)?;
        prop_assert_eq!(&sides[0].held, &want[0]);
        prop_assert_eq!(&sides[1].held, &want[1]);
    }

    /// Law 270: two holders of one whole set end after at most two letters,
    /// and the second letter has no object. A holder of no object owes no
    /// answer to a holder of none.
    #[test]
    fn law_270_two_that_want_nothing_end(objects in a_history(), masks in a_masks()) {
        let held = share(&objects, Masks { husks: 0, holes: 0, ..masks });
        let mut sides = [held.clone(), held].map(Holder::new);
        let first = sides[0].tell(usize::MAX).expect("no report was heard");
        sides[1].hear(first);
        let Some(second) = sides[1].tell(usize::MAX) else {
            prop_assert!(sides[1].held.is_empty());
            return Ok(());
        };
        prop_assert!(second.prints.is_empty());
        sides[0].hear(second);
        prop_assert_eq!(sides[0].tell(usize::MAX), None);
    }

    /// Law 271: what is reached only grows with the letters, and it is the
    /// same when a letter's objects arrive before its report or after it.
    /// To hear a letter twice is to hear it once.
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
            let again = Holder { peer: Peer::new(after.peer.names().clone()), ..after.clone() };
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
    /// reaches. The same report makes the two equal, and they are equal
    /// without one where the first heard none.
    #[test]
    fn law_271_the_names_make_the_peer_again(
        objects in a_history(),
        mine in a_masks(),
        first in any::<u16>(),
        script in a_learned(),
        (both, more) in any::<(u16, u16)>(),
    ) {
        let (mut peer, _) = learn(&objects, first, &script);
        let mut again = Peer::new(peer.names().clone());
        prop_assert_eq!(again.names(), peer.names());

        let dag = open(&share(&objects, mine));
        let reached = |peer: &Peer| -> BTreeSet<Hash> {
            peer.reached(&dag).expect("reads").iter().copied().collect()
        };
        prop_assert_eq!(reached(&again), reached(&peer));
        if script.iter().all(|step| matches!(step, Learned::Extended(_))) {
            prop_assert_eq!(&again, &peer);
        }

        let report = a_report(&objects, both, more);
        again.hear(report.clone());
        peer.hear(report);
        prop_assert_eq!(again, peer);
    }

    /// Law 272: a holder that lost its store gets again what the other can
    /// send, and what the other knows as reached stays.
    #[test]
    fn law_272_a_lost_store_is_sent_again(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        let most = 3 * objects.len() + 4;
        connect(&mut sides, 0, limit, most)?;
        let reached = sides[0].reached();
        sides[1] = Holder::new(Held::new());
        connect(&mut sides, 1, limit, most)?;
        if let Some(letter) = sides[0].tick(limit) {
            answers(&mut sides, 0, letter, limit, most)?;
        }
        prop_assert_eq!(names(&sides[1].held), names(&sendable(&sides[0].held)));
        prop_assert!(reached.is_subset(&sides[0].reached()));
    }

    /// Law 272: a letter that was sent before a holder lost its store, and
    /// arrives after it, can look like an answer, so that both owe nothing.
    /// The next connection of either one ends the silence. The answer to it
    /// can be the last letter that its writer sent, and then the clock of the
    /// writer sends it.
    #[test]
    fn law_272_an_old_letter_can_hide_a_loss(objects in a_history(), who in 0..2_usize) {
        let whole = share(&objects, Masks { seeds: u16::MAX, holes: 0, husks: 0 });
        let mut sides = [Holder::new(Held::new()), Holder::new(Held::new())];
        let old = sides[1].tick(usize::MAX).expect("no report was heard");
        sides[1].held = whole.clone();
        connect(&mut sides, 0, usize::MAX, 5)?;
        prop_assert_eq!(&sides[0].held, &whole);

        sides[0] = Holder::new(Held::new());
        sides[0].hear(old);
        prop_assert_eq!(sides[0].tell(usize::MAX), None);
        prop_assert_eq!(sides[1].tell(usize::MAX), None);

        connect(&mut sides, who, usize::MAX, 5)?;
        if let Some(letter) = sides[1].tick(usize::MAX) {
            answers(&mut sides, 1, letter, usize::MAX, 5)?;
        }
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
        if swap {
            let letter = sides[1].tell(usize::MAX).expect("no report was heard");
            sides[0].hear(letter);
        }
        let Some(letter) = sides[0].tell(usize::MAX) else {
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

        // The signature of this report under another report.
        let other = Report { both: report.more.clone(), more: report.both.clone() };
        if other != report {
            let print = |report: &Report| Letter { report: report.clone(), prints: vec![] }.print();
            let inner = |report: &Report| {
                let text = print(report);
                let start = text.find("Report(").expect("a report");
                text[start..text.rfind(", prints=").expect("prints")].to_owned()
            };
            let changed = sent.print().replacen(&inner(&report), &inner(&other), 1);
            let changed = Letter::<SignedReport>::parse(&changed).expect("a letter");
            prop_assert_eq!(opens(&changed, &bo_key), None);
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
        let letter = Holder::new(share(&objects, masks)).tell(0).expect("no report was heard");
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

        let from = letter.find("report=Report(").expect("a report") + "report=".len();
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
            let print_of = |name: &Hash| Some(held.get(name)?.clone().into_bytes());
            clone.receive(names(held), &print_of, Sender::Stranger).expect("a closed set");
            clone
        };
        let clones = [clone_of(&a), clone_of(&b)];
        sync(&clones[0], &clones[1], Sender::Stranger).expect("syncs");
        sync(&clones[1], &clones[0], Sender::Stranger).expect("syncs");
        let mut sides = [a, b].map(Holder::new);
        connect(&mut sides, 0, limit, 3 * objects.len() + 4)?;
        for (side, clone) in sides.iter().zip(&clones) {
            let synced = clone.held().expect("reads").dag;
            let exchanged = open(&side.held);
            prop_assert_eq!(exchanged.objects(), synced.objects());
        }
    }
}
