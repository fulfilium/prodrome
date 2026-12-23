//! Two holders of one store that exchange letters (SPEC §3, "An
//! exchange"; laws 266 to 272).
//!
//! Each holder has objects of one drawn history: most of what a drawn
//! object rests on, sometimes with a hole, and a husk in place of some of
//! the letters that have a sealed part. A script of steps writes, sends,
//! loses, repeats and reorders letters, starts a program again, and empties
//! a store.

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

/// `held` with `more`: a name that a holder has keeps its print.
fn joined(held: &Held, more: Held) -> Held {
    let mut all = more;
    all.extend(held.clone());
    all
}

/// What each of two holders has once each has all that the other can send.
/// An object that arrives can complete an object that waited, so the join
/// is taken until it adds nothing.
fn settled(mut a: Held, mut b: Held) -> [Held; 2] {
    loop {
        let next = [joined(&a, sendable(&b)), joined(&b, sendable(&a))];
        if [a.len(), b.len()] == [next[0].len(), next[1].len()] {
            return next;
        }
        [a, b] = next;
    }
}

/// One holder: its prints, what it knows of the other, and the reported
/// names that its device keeps.
#[derive(Debug, Clone)]
struct Holder {
    held: Held,
    peer: Peer,
    kept: BTreeSet<Hash>,
}

impl Holder {
    fn new(held: Held) -> Holder {
        Holder {
            held,
            peer: Peer::new([]),
            kept: BTreeSet::new(),
        }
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
            self.held.entry(name).or_insert_with(|| text.clone());
        }
    }

    fn hear(&mut self, letter: Letter) {
        self.take(&letter.prints);
        self.kept.extend(self.peer.hear(letter.report));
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
            Step::Tell { who, limit } => mail[1 - who].extend(sides[*who].tell(*limit)),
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
            Step::Restart { who } => sides[*who].peer = Peer::new(sides[*who].kept.clone()),
            Step::Wipe { who } => sides[*who] = Holder::new(Held::new()),
        }
    }
    Ok(())
}

/// Each letter arrives and is answered, from a letter of `sides[0]` on,
/// until one of the two owes nothing: how many letters went.
fn answer(sides: &mut [Holder; 2], limit: usize, most: usize) -> Result<usize, TestCaseError> {
    let mut sent = 0;
    while let Some(letter) = sides[sent % 2].tell(limit) {
        prop_assert!(sent < most, "the exchange goes on after {} letters", most);
        sent += 1;
        sides[sent % 2].hear(letter);
    }
    Ok(sent)
}

fn names(held: &Held) -> BTreeSet<Hash> {
    held.keys().copied().collect()
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 266: after any script, once letters arrive again, the exchange
    /// ends, and each holder has what it had and all that the other can
    /// send, for any limit. A script that ends in a letter lost leaves the
    /// same letter owed. A holder that lost its store first sends its letter,
    /// owed or not (law 269).
    #[test]
    fn law_266_letters_that_arrive_again_join_the_two_sets(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        script in a_script(),
        limit in a_limit(),
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        run(&objects, &mut sides, &script, |_, _, _| Ok(()))?;
        let want = settled(sides[0].held.clone(), sides[1].held.clone());
        // Each letter but the first two and the last two adds an object to
        // one holder, or to what the two know that both hold.
        let most = 3 * objects.len() + 4;
        for who in 0..2 {
            let lost = |step: &Step| matches!(step, Step::Wipe { who: of } if *of == who);
            if script.iter().any(lost) {
                let letter = sides[who].letter(limit);
                sides[1 - who].hear(letter);
            }
        }
        // A holder that owes nothing at first leaves the other to begin.
        answer(&mut sides, limit, most)?;
        sides.reverse();
        answer(&mut sides, limit, most)?;
        sides.reverse();
        prop_assert_eq!(&sides[0].held, &want[0]);
        prop_assert_eq!(&sides[1].held, &want[1]);
        // What a holder can send and the other holds was reached.
        for (mine, other) in [(0, 1), (1, 0)] {
            let sent = names(&sendable(&sides[mine].held));
            prop_assert!(sent.is_subset(&names(&sides[other].held)));
        }
    }

    /// Law 267: two holders of one whole set end after at most two letters,
    /// and the second letter has no object. A holder of no object owes no
    /// answer to a holder of none.
    #[test]
    fn law_267_two_that_want_nothing_end(objects in a_history(), masks in a_masks()) {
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

    /// Law 268: what is reached only grows with the letters, and it is the
    /// same when a letter's objects arrive before its report or after it.
    /// To hear a letter twice is to hear it once.
    #[test]
    fn law_268_what_is_reached_only_grows(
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
            beside.peer.extend(after.kept.clone());
            beside.take(&letter.prints);
            prop_assert_eq!(beside.reached(), after.reached());

            // The device's names give the same marks after a restart.
            let again = Holder { peer: Peer::new(after.kept.clone()), ..after.clone() };
            prop_assert_eq!(again.reached(), after.reached());
            Ok(())
        })?;
    }

    /// Law 269: a holder that lost its store gets again what the other can
    /// send, and what the other knows as reached stays.
    #[test]
    fn law_269_a_lost_store_is_sent_again(
        objects in a_history(),
        a in a_masks(),
        b in a_masks(),
        limit in a_limit(),
    ) {
        let mut sides = [a, b].map(|masks| Holder::new(share(&objects, masks)));
        let most = 3 * objects.len() + 4;
        answer(&mut sides, limit, most)?;
        let reached = sides[0].reached();
        sides[1] = Holder::new(Held::new());
        // The holder of the new store speaks first, as it knows nobody.
        sides.reverse();
        answer(&mut sides, limit, most)?;
        sides.reverse();
        prop_assert_eq!(names(&sides[1].held), names(&sendable(&sides[0].held)));
        prop_assert!(reached.is_subset(&sides[0].reached()));
    }

    /// Law 269: a letter that was sent before a holder lost its store, and
    /// arrives after it, can look like an answer, so that both owe nothing.
    /// The letter of the holder that lost its store, owed or not, starts the
    /// exchange again.
    #[test]
    fn law_269_an_old_letter_can_hide_a_loss(objects in a_history()) {
        let whole = share(&objects, Masks { seeds: u16::MAX, holes: 0, husks: 0 });
        let mut sides = [Holder::new(Held::new()), Holder::new(Held::new())];
        let old = sides[1].tell(usize::MAX).expect("no report was heard");
        sides[1].held = whole.clone();
        answer(&mut sides, usize::MAX, 4)?;
        prop_assert_eq!(&sides[0].held, &whole);

        sides[0] = Holder::new(Held::new());
        sides[0].hear(old);
        prop_assert_eq!(sides[0].tell(usize::MAX), None);
        prop_assert_eq!(sides[1].tell(usize::MAX), None);

        let letter = sides[0].letter(usize::MAX);
        sides[1].hear(letter);
        sides.reverse();
        answer(&mut sides, usize::MAX, 4)?;
        prop_assert_eq!(&sides[1].held, &whole);
    }

    /// Law 270: a signed report opens for its reader alone, and gives the key
    /// that signed it: a report with another key or other names opens for
    /// nobody. So a letter by a third writer changes no other `Peer`. A letter
    /// reads back from its print.
    #[test]
    fn law_270_a_report_opens_for_its_reader_and_names_its_writer(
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

    /// Law 272: a signature under one word verifies under no other word: an
    /// object, a report and the bytes of an application, also where the
    /// bytes are those that the signature of an object or a report covers.
    #[test]
    fn law_272_a_signature_under_one_word_verifies_under_no_other(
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

    /// Law 271: a text is an object exactly when it is the canonical print
    /// of one, and its name is the hash of the text. A set read from texts
    /// is the set of the objects among them, in any order.
    #[test]
    fn law_271_a_strangers_text_is_read_in_its_one_form(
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

    /// Law 266 between two clones: the exchange gives each clone the set
    /// that `sync` in both directions gives it.
    #[test]
    fn law_266_two_clones_exchange_as_they_sync(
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
        answer(&mut sides, limit, 3 * objects.len() + 4)?;
        for (side, clone) in sides.iter().zip(&clones) {
            let synced = clone.held().expect("reads").dag;
            let exchanged = open(&side.held);
            prop_assert_eq!(exchanged.objects(), synced.objects());
        }
    }
}
