//! Two sides of a page that exchange texts and names (SPEC §9, laws 263 and
//! 264). Each side holds objects of one history of letters: most of what a
//! drawn object rests on, sometimes with a hole, and a husk in place of
//! some of the letters that have a sealed part.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::dag::Dag;
use prodrome::event::{canonical_envelope, Envelope, Hash};
use prodrome::store::HuskObject;
use proptest::prelude::*;
use serde_json::{json, Value};

use crate::cases;
use crate::husk::letter::{Letter, LetterVocabulary, Part};
use crate::husk::wrote;
use crate::unread::draw::history;
use crate::Opening;

/// What one side holds: a print under each name, a whole or a husk.
type Held = BTreeMap<Hash, String>;

/// One history, and what two sides hold of it.
#[derive(Debug, Clone)]
struct Two {
    a: Held,
    b: Held,
}

/// Which objects of a history one side holds, a bit for each object.
#[derive(Debug, Clone, Copy)]
struct Masks {
    /// The side holds each of these objects and all that it rests on.
    seeds: u16,
    /// But not these, so that what rests on one of them waits.
    holes: u16,
    /// It holds the husk of each of these that has a sealed part.
    husks: u16,
}

fn a_masks() -> impl Strategy<Value = Masks> {
    let holes =
        prop_oneof![3 => Just(0), 1 => any::<(u16, u16, u16)>().prop_map(|(a, b, c)| a & b & c)];
    let husks = prop_oneof![1 => Just(0), 2 => any::<u16>()];
    (any::<u16>(), holes, husks).prop_map(|(seeds, holes, husks)| Masks {
        seeds,
        holes,
        husks,
    })
}

fn a_part() -> impl Strategy<Value = Part> {
    prop_oneof![
        1 => "[a-z]{0,3}".prop_map(Part::Clear),
        3 => "[0-9a-f]{2}".prop_map(|sealed| Part::Boxed { key: "k0".to_owned(), sealed }),
    ]
}

/// A history of a genesis and up to nine letters, each resting on the
/// earlier letters that its bits name.
fn a_history() -> impl Strategy<Value = Vec<(Hash, Envelope<Letter>)>> {
    prop::collection::vec((a_part(), any::<u64>()), 1..10).prop_map(|drawn| {
        let events: Vec<(Letter, u64)> = (0..)
            .zip(drawn)
            .map(|(minute, (part, under))| (wrote(minute, part), under))
            .collect();
        history(&events)
    })
}

fn texts<'t>(prints: impl IntoIterator<Item = &'t String>) -> String {
    json!(prints.into_iter().collect::<Vec<_>>()).to_string()
}

fn replica(opening: Opening) -> crate::Replica<Letter> {
    crate::Replica::<Letter>::at(LetterVocabulary, opening)
}

/// A side, opened as its own keeper, which is how it holds its husks.
fn open(held: &Held) -> crate::Replica<Letter> {
    let rows: Vec<Value> = held
        .iter()
        .map(|(name, text)| json!({ "hash": name.to_hex(), "text": text }))
        .collect();
    replica(Opening::keeper(&json!(rows).to_string()).expect("the shape"))
}

fn taken(
    objects: &[(Hash, Envelope<Letter>)],
    under: &Dag<Letter>,
    masks: Masks,
) -> BTreeSet<Hash> {
    let bit = |mask: u16, at: usize| mask >> at & 1 == 1;
    let seeds: BTreeSet<Hash> = objects
        .iter()
        .enumerate()
        .filter(|(at, _)| bit(masks.seeds, *at))
        .map(|(_, (name, _))| *name)
        .collect();
    let mut held = under.closure(seeds);
    for (at, (name, _)) in objects.iter().enumerate() {
        if bit(masks.holes, at) {
            held.remove(name);
        }
    }
    held
}

fn side(objects: &[(Hash, Envelope<Letter>)], under: &Dag<Letter>, masks: Masks) -> Held {
    let held = taken(objects, under, masks);
    objects
        .iter()
        .enumerate()
        .filter(|(_, (name, _))| held.contains(name))
        .map(|(at, (name, envelope))| {
            let husk = if let Envelope::Change(change) = envelope {
                HuskObject::of(change).filter(|_| masks.husks >> at & 1 == 1)
            } else {
                None
            };
            let text = husk.map_or_else(|| canonical_envelope(envelope), |husk| husk.print());
            (*name, text)
        })
        .collect()
}

/// The DAG of the whole history, which the masks take their closures in.
fn whole(objects: &[(Hash, Envelope<Letter>)]) -> Dag<Letter> {
    let held: Held = objects
        .iter()
        .map(|(name, envelope)| (*name, canonical_envelope(envelope)))
        .collect();
    open(&held).read().expect("reads").dag.clone()
}

fn a_two() -> impl Strategy<Value = Two> {
    (a_history(), a_masks(), a_masks()).prop_map(|(objects, a, b)| {
        let under = whole(&objects);
        Two {
            a: side(&objects, &under, a),
            b: side(&objects, &under, b),
        }
    })
}

fn parsed(answer: &str) -> Value {
    serde_json::from_str(answer).expect("json")
}

fn since(replica: &crate::Replica<Letter>, theirs: &[String]) -> Value {
    parsed(&crate::since(replica, &json!(theirs).to_string()).expect("answers"))
}

fn strings(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).expect("a list of strings")
}

/// What a side lists: `hold` and `unsendable` together.
fn listed(side: &crate::Replica<Letter>) -> Vec<String> {
    let answer = since(side, &[]);
    let mut names = strings(&answer["hold"]);
    names.extend(strings(&answer["unsendable"]));
    names
}

/// The objects of an answer, as a side holds them.
fn objects(answer: &Value) -> Vec<(Hash, String)> {
    rows(&answer["since"])
}

/// The `[{hash, text}]` of an answer.
fn rows(answer: &Value) -> Vec<(Hash, String)> {
    answer
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            let text = row["text"].as_str().expect("a text").to_owned();
            let name = Hash::of_bytes(text.as_bytes());
            assert_eq!(
                row["hash"],
                name.to_hex(),
                "an answer's text has its own name"
            );
            (name, text)
        })
        .collect()
}

/// `held` with `more`: a name that a side holds keeps its print.
fn joined(held: &Held, more: impl IntoIterator<Item = (Hash, String)>) -> Held {
    let mut all = held.clone();
    for (name, text) in more {
        all.entry(name).or_insert(text);
    }
    all
}

/// The history of a set: each object's name, and whether it is a husk.
fn holds(held: &Held) -> (BTreeSet<Hash>, BTreeSet<Hash>) {
    let side = open(held);
    let dag = side.read().expect("reads").dag;
    (dag.objects().keys().cloned().collect(), dag.husks().clone())
}

/// The part of a side that a stranger takes: what a stranger reads from its
/// texts (law 44).
fn sendable(held: &Held) -> Held {
    let stranger = replica(Opening::stranger(&texts(held.values())).expect("the shape"));
    let dag = stranger.read().expect("reads").dag;
    held.iter()
        .filter(|(name, _)| dag.get(name).is_some())
        .map(|(name, text)| (*name, text.clone()))
        .collect()
}

/// Every answer of a replica about its history, without what it leaves out.
fn answers(replica: &crate::Replica<Letter>) -> Vec<Value> {
    [
        crate::tips(replica),
        crate::since(replica, "[]"),
        crate::readings(replica, None, "[]"),
    ]
    .into_iter()
    .map(|answer| {
        let mut answer = parsed(&answer.expect("answers"));
        answer
            .as_object_mut()
            .expect("an object")
            .remove("excluded");
        answer
    })
    .collect()
}

proptest! {
    #![proptest_config(cases::cases(256))]

    /// Law 263: a replica of a stranger's texts answers the same for any
    /// order of them with repeats, and a text that is no object changes no
    /// answer about the history.
    #[test]
    fn law_263_a_strangers_texts_are_a_set(
        objects in a_history(),
        order in prop::collection::vec(any::<prop::sample::Index>(), 0..30),
        cut in any::<prop::sample::Index>(),
        noise in ".{0,40}",
    ) {
        let prints: Vec<String> = objects.iter().map(|(_, e)| canonical_envelope(e)).collect();
        let once = replica(Opening::stranger(&texts(&prints)).expect("the shape"));

        // Some of the prints, in a drawn order, then each of them once.
        let mut again: Vec<String> = order.iter().map(|at| at.get(&prints).clone()).collect();
        again.extend(prints.iter().rev().cloned());
        let mixed = replica(Opening::stranger(&texts(&again)).expect("the shape"));
        prop_assert_eq!(answers(&once), answers(&mixed));
        prop_assert_eq!(crate::verify(&once), crate::verify(&mixed));

        // A print cut short, a drawn text, and half of a surrogate pair,
        // which JSON can write and no Rust string can hold.
        let cut_short = cut.get(&prints);
        let cut_short = &cut_short[..cut.index(cut_short.len())];
        let mut list = vec![r#""\ud800""#.to_owned(), json!(cut_short).to_string()];
        list.push(json!(noise).to_string());
        list.extend(prints.iter().map(|print| json!(print).to_string()));
        let with_noise = replica(
            Opening::stranger(&format!("[{}]", list.join(","))).expect("the shape"),
        );
        prop_assert_eq!(answers(&once), answers(&with_noise));
    }

    /// Law 264: what `A` answers to the names that `B` lists, joined to `B`,
    /// holds what `B` joined with the sendable part of `A` holds. The answer
    /// is antitone in the listed names. When each side holds the sendable
    /// part of the other, neither answer has an object. With no husk, `hold`
    /// is the tips and nothing is unsendable.
    #[test]
    fn law_264_an_answer_brings_the_sendable_part(
        two in a_two(),
        more in any::<prop::sample::Index>(),
    ) {
        let Two { a, b } = two;
        let (ada, bo) = (open(&a), open(&b));
        let theirs = listed(&bo);
        let answer = since(&ada, &theirs);
        let after = joined(&b, objects(&answer));
        prop_assert_eq!(holds(&after), holds(&joined(&b, sendable(&a))));

        // More listed names, no more objects.
        let mut longer = theirs.clone();
        if !a.is_empty() {
            let names: Vec<&Hash> = a.keys().collect();
            longer.push(more.get(&names).to_hex());
        }
        let less: BTreeSet<Hash> = objects(&since(&ada, &longer)).into_iter().map(|o| o.0).collect();
        let all: BTreeSet<Hash> = objects(&answer).into_iter().map(|o| o.0).collect();
        prop_assert!(less.is_subset(&all));

        // Each side takes the other's sendable part until both hold it: an
        // object that waited can complete a side's own, so it may take two
        // steps. Then neither side has an object for the other.
        let (mut ada_all, mut bo_all) = (a.clone(), b.clone());
        loop {
            let next_ada = joined(&ada_all, sendable(&bo_all));
            let next_bo = joined(&bo_all, sendable(&next_ada));
            if (next_ada.len(), next_bo.len()) == (ada_all.len(), bo_all.len()) {
                break;
            }
            (ada_all, bo_all) = (next_ada, next_bo);
        }
        let (ada_all, bo_all) = (open(&ada_all), open(&bo_all));
        prop_assert_eq!(objects(&since(&ada_all, &listed(&bo_all))), vec![]);
        prop_assert_eq!(objects(&since(&bo_all, &listed(&ada_all))), vec![]);

        if ada.read().expect("reads").dag.husks().is_empty() {
            let tips = parsed(&crate::tips(&ada).expect("answers"));
            prop_assert_eq!(&answer["hold"], &tips["tips"]);
            prop_assert_eq!(&answer["unsendable"], &json!([]));
        }
    }
}

/// What a side has and what it was last told that the other side has.
#[derive(Clone)]
struct Side {
    mine: Held,
    theirs: Vec<String>,
}

/// One message: `hold`, `unsendable` and the texts.
struct Message {
    names: Vec<String>,
    prints: Vec<String>,
}

fn tell(side: &Side) -> Message {
    let answer = since(&open(&side.mine), &side.theirs);
    let mut names = strings(&answer["hold"]);
    names.extend(strings(&answer["unsendable"]));
    Message {
        names,
        prints: objects(&answer).into_iter().map(|o| o.1).collect(),
    }
}

/// The `turn` of `docs/design-two-owners.md`, section 5: hear a message, and
/// answer when it brought a print or this side has one for the other.
/// `then` is what the program writes between the two.
fn turn(side: &mut Side, heard: Message, then: impl FnOnce(&mut Held)) -> Option<Message> {
    let before = side.mine.len();
    let prints = heard
        .prints
        .into_iter()
        .map(|text| (Hash::of_bytes(text.as_bytes()), text));
    side.mine = joined(&side.mine, prints);
    let brought = side.mine.len() > before;
    then(&mut side.mine);
    side.theirs = heard.names;
    let answer = tell(side);
    (brought || !answer.prints.is_empty()).then_some(answer)
}

proptest! {
    #![proptest_config(cases::cases(256))]

    /// Law 264: two sides that exchange by the note's `turn` end, each with
    /// what it held and the whole sendable part of the other.
    #[test]
    fn law_264_two_sides_that_take_turns_end(two in a_two()) {
        let Two { a, b } = two;
        let mut sides = [a.clone(), b.clone()].map(|mine| Side { mine, theirs: vec![] });
        let mut message = Some(tell(&sides[0]));
        // A side with no object that waits needs at most 4 messages. An
        // object that waits can cost one more message for each object that
        // completes it.
        let waits = |side: &Held| holds(side).0.len() < side.len();
        let most = if waits(&a) || waits(&b) {
            joined(&a, b.clone()).len() + 3
        } else {
            4
        };
        let mut sent = 0;
        while let Some(heard) = message {
            sent += 1;
            prop_assert!(sent <= most, "the exchange goes on");
            message = turn(&mut sides[sent % 2], heard, |_| {});
        }
        let [ada, bo] = sides;
        prop_assert_eq!(holds(&ada.mine), holds(&joined(&a, sendable(&bo.mine))));
        prop_assert_eq!(holds(&bo.mine), holds(&joined(&b, sendable(&ada.mine))));
    }
}

/// The genesis that a replica's history holds, the one of `a_history`.
fn genesis(replica: &crate::Replica<Letter>) -> Option<String> {
    let tips = parsed(&crate::tips(replica).expect("answers"));
    let heads = tips["heads"].as_object().expect("an object");
    heads.keys().next().cloned()
}

fn snapshot(replica: &mut crate::Replica<Letter>, genesis: Option<String>) -> Value {
    parsed(&crate::snapshot(replica, genesis).expect("writes"))
}

/// The program writes a snapshot, where its history holds a genesis.
fn write_a_snapshot(mine: &mut Held) {
    let mut replica = open(mine);
    if let Some(genesis) = genesis(&replica) {
        let made = snapshot(&mut replica, Some(genesis));
        *mine = joined(mine, rows(&made["objects"]));
    }
}

/// Law 265 of a replica whose history holds `genesis`.
fn a_snapshot_is_one_tip(
    replica: &mut crate::Replica<Letter>,
    genesis: &str,
) -> Result<(), TestCaseError> {
    let readings = |replica: &crate::Replica<Letter>| answers(replica)[2].clone();
    let (read, listed_before) = (readings(replica), since(replica, &[]));

    let made = snapshot(replica, Some(genesis.to_owned()));
    let name = &made["hash"];
    let tips = parsed(&crate::tips(replica).expect("answers"));
    prop_assert_eq!(&tips["heads"][genesis], &json!([name]));
    prop_assert_eq!(readings(replica), read);

    let dag = replica.read().expect("reads").dag;
    let husked = dag.husks().iter().any(|husk| dag.get(husk).is_some());
    let listed_after = since(replica, &[]);
    if husked {
        prop_assert_eq!(&listed_after["hold"], &listed_before["hold"]);
        let unsendable = strings(&listed_after["unsendable"]);
        prop_assert!(unsendable.contains(&name.as_str().expect("a name").to_owned()));
    } else {
        prop_assert_eq!(&listed_after["hold"], &json!([name]));
        prop_assert_eq!(&listed_after["unsendable"], &json!([]));
    }

    let again = snapshot(replica, None);
    prop_assert_eq!(again, json!({ "hash": name, "objects": [] }));
    Ok(())
}

proptest! {
    #![proptest_config(cases::cases(256))]

    /// Law 265: after `snapshot(g)` the objects of `g` have one tip, no
    /// reading changes, and a second call writes nothing. With no husk in
    /// the history, `hold` is that one name. With one, the snapshot rests
    /// on it, so `hold` is as before.
    #[test]
    fn law_265_a_snapshot_is_one_tip_and_changes_no_reading(two in a_two()) {
        let mut ada = open(&two.a);
        let held = genesis(&ada);
        prop_assume!(held.is_some());
        a_snapshot_is_one_tip(&mut ada, &held.expect("assumed"))?;
    }

    /// Law 265: two sides that exchange by the note's `turn`, and write
    /// snapshots at the turns that `writes` draws, end as law 264 ends
    /// them. Law 265 holds of what a side then holds, snapshots written
    /// apart included.
    #[test]
    fn law_265_two_sides_that_write_snapshots_still_end(two in a_two(), writes in any::<u64>()) {
        let Two { a, b } = two;
        let writes_at = |sent: usize| writes >> (sent % 64) & 1 == 1;
        let mut sides = [a.clone(), b.clone()].map(|mine| Side { mine, theirs: vec![] });
        if writes_at(0) {
            write_a_snapshot(&mut sides[0].mine);
        }
        let mut message = Some(tell(&sides[0]));
        let most = joined(&a, b.clone()).len() + 6;
        let mut sent = 0;
        while let Some(heard) = message {
            sent += 1;
            prop_assert!(sent <= most, "the exchange goes on");
            message = turn(&mut sides[sent % 2], heard, |mine| {
                if writes_at(sent) {
                    write_a_snapshot(mine);
                }
            });
        }
        let [ada, bo] = sides;
        prop_assert_eq!(holds(&ada.mine), holds(&joined(&ada.mine, sendable(&bo.mine))));
        prop_assert_eq!(holds(&bo.mine), holds(&joined(&bo.mine, sendable(&ada.mine))));
        prop_assert_eq!(holds(&ada.mine), holds(&joined(&ada.mine, sendable(&b))));
        prop_assert_eq!(holds(&bo.mine), holds(&joined(&bo.mine, sendable(&a))));
        let mut ada = open(&ada.mine);
        if let Some(held) = genesis(&ada) {
            a_snapshot_is_one_tip(&mut ada, &held)?;
        }
    }
}

/// Three letters that rest on the genesis alone, the first of them sealed.
fn three_apart() -> Vec<(Hash, Envelope<Letter>)> {
    let sealed = Part::Boxed {
        key: "k0".to_owned(),
        sealed: "00ff".to_owned(),
    };
    let clear = || Part::Clear("open".to_owned());
    history(&[
        (wrote(0, sealed), 0),
        (wrote(1, clear()), 0),
        (wrote(2, clear()), 0),
    ])
}

/// What a side that takes all of `three_apart` holds, but for `masks`.
fn of_three(holes: u16, husks: u16) -> Held {
    let objects = three_apart();
    let masks = Masks {
        seeds: u16::MAX,
        holes,
        husks,
    };
    side(&objects, &whole(&objects), masks)
}

/// A snapshot over a husk rests on the husk, so no stranger takes it, and
/// `hold` is as long as it was.
#[test]
fn a_snapshot_over_a_husk_does_not_shorten_hold() {
    let mut ada = open(&of_three(0, u16::MAX));
    let before = since(&ada, &[]);
    assert_eq!(strings(&before["hold"]).len(), 2);
    assert_eq!(strings(&before["unsendable"]).len(), 1);
    snapshot(&mut ada, None);
    let after = since(&ada, &[]);
    assert_eq!(after["hold"], before["hold"]);
    assert_eq!(strings(&after["unsendable"]).len(), 2);
}

/// A replica that lacks an object beneath a snapshot holds the snapshot
/// waiting, and reads each letter that it has.
#[test]
fn a_snapshot_over_a_gap_waits_alone() {
    let mut all = of_three(0, 0);
    let before = all.len();
    write_a_snapshot(&mut all);
    assert_eq!(all.len(), before + 1);
    let lacked = three_apart()[1].0;
    all.remove(&lacked).expect("held");
    let gapped = open(&all);
    let read = gapped.read().expect("reads");
    assert_eq!(read.dag.objects().len(), before - 1);
    assert_eq!(strings(&since(&gapped, &[])["hold"]).len(), 2);
}

/// Snapshots written apart are two tips, so `hold` has two names, and the
/// next snapshot joins them.
#[test]
fn the_next_snapshot_joins_two_written_apart() {
    // Each side lacks one of the two clear letters.
    let [mut ada, mut bo] = [1 << 2, 1 << 3].map(|hole| of_three(hole, 0));
    write_a_snapshot(&mut ada);
    write_a_snapshot(&mut bo);
    let mut both = open(&joined(&ada, bo));
    assert_eq!(strings(&since(&both, &[])["hold"]).len(), 2);
    snapshot(&mut both, None);
    assert_eq!(strings(&since(&both, &[])["hold"]).len(), 1);
}
