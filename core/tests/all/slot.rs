//! SPEC §3's sealed slots and laws 142 to 145, over the deposit schema
//! (`../schemas/deposit.rs`), whose events hold slots sealed under keys of
//! a keyring.
//!
//! Laws 142 and 144 read one slot. Laws 143 and 145 append a history of
//! deposits to a store on disk, erase one key, and compare the store with a
//! copy of it that holds every change whole.

use crate::store_laws::{copy_prints, directory, Scratch};

use std::collections::BTreeSet;

use prodrome::event::{Actor, Hash};
use prodrome::laws::Registers;
use prodrome::literal::{parse_literal, print_literal, Datetime, Table};
use prodrome::policy::Untrusted;
use prodrome::slot::{
    erase, KeyState, Keyring, Live, NotOpened, Opener, Read, Sealed, Slot, SlotKey, DROPPED, SEALED,
};
use prodrome::store::EventStore;
use proptest::prelude::*;

#[path = "../schemas/deposit.rs"]
pub(crate) mod deposit;

use deposit::{Deposit, Id, Says};

type Store = EventStore<Deposit>;

/// The secret of the key `index`: drawn bytes, with the index in the first
/// byte, so that the keys of a case differ also where the bytes shrink.
fn secret(index: u8, drawn: [u8; 32]) -> [u8; 32] {
    let mut secret = drawn;
    secret[0] = index;
    secret
}

/// The instant `minute` minutes after nine on a fixed day.
fn minute(minute: u32) -> Datetime {
    Datetime::new(2026, 10, 1, 9 + minute / 60, minute % 60, 0, 0).expect("an instant")
}

/// The key `name` of `keyring`, live at `at`.
fn live<'k>(keyring: &'k Keyring, name: &Hash, at: Datetime) -> Live<'k> {
    match keyring.state(name, at) {
        Some(KeyState::Live(live)) => live,
        state => panic!("the key is live at {at:?}, and reads {state:?}"),
    }
}

/// The key `name` of `keyring` as an opener, live or expired at `at`.
fn opener<'k>(keyring: &'k Keyring, name: &Hash, at: Datetime) -> Opener<'k> {
    match keyring.state(name, at) {
        Some(KeyState::Live(live)) => live.opener(),
        Some(KeyState::Expired(opener)) => opener,
        state => panic!("the key is kept at {at:?}, and reads {state:?}"),
    }
}

/// The sealed form of `slot`.
fn sealed(slot: &Slot) -> &Sealed {
    match slot {
        Slot::Sealed(sealed) => sealed,
        Slot::Dropped(key) => panic!("a seal makes a sealed slot, and this one drops {key:?}"),
    }
}

/// `slot` printed as text, and parsed back with the constructors of both
/// forms of a slot.
fn reprinted(slot: &Slot) -> Slot {
    let text = print_literal(&slot.to_value());
    let value = parse_literal(&text, &Table(&[SEALED, DROPPED])).expect("parses");
    Slot::from_value(&value).expect("a slot")
}

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// Law 142: an open after a seal answers the content while the key is
    /// kept, live or expired, also after a print and a parse of the slot.
    /// The key is live exactly before its end. Another key does not open
    /// the slot, and a box with one byte changed does not authenticate.
    #[test]
    fn an_open_after_a_seal_is_the_identity_while_the_key_is_kept(
        drawn in prop::array::uniform32(any::<u8>()),
        other in prop::array::uniform32(any::<u8>()),
        nonce in prop::array::uniform24(any::<u8>()),
        content in prop::collection::vec(any::<u8>(), 0..64),
        until in 1..120_u32,
        at in 0..240_u32,
        flip in any::<prop::sample::Index>(),
    ) {
        let mut keyring = Keyring::new();
        let name = keyring.keep(SlotKey::from_bytes(secret(0, drawn)), minute(until)).expect("kept");
        let other = keyring.keep(SlotKey::from_bytes(secret(1, other)), minute(until)).expect("kept");
        let slot = live(&keyring, &name, minute(0)).seal(nonce, &content).expect("seals");
        prop_assert_eq!(slot.key(), &name);
        prop_assert_eq!(&reprinted(&slot), &slot);
        prop_assert_eq!(
            matches!(keyring.state(&name, minute(at)), Some(KeyState::Live(_))),
            at < until
        );
        let opened = opener(&keyring, &name, minute(at)).open(sealed(&slot)).expect("opens");
        prop_assert_eq!(&opened, &content);
        prop_assert_eq!(keyring.read(&slot), Ok(Read::Open(content.clone())));
        prop_assert_eq!(
            opener(&keyring, &other, minute(at)).open(sealed(&slot)),
            Err(NotOpened::OtherKey { slot: name.clone(), key: other })
        );
        let print = print_literal(&slot.to_value());
        let start = print.find("box='").expect("a sealed slot prints its box") + "box='".len();
        let end = start + print[start..].find('\'').expect("the box ends");
        let mut changed = print.clone().into_bytes();
        let at = start + flip.index(end - start);
        changed[at] = if changed[at] == b'0' { b'1' } else { b'0' };
        let changed = String::from_utf8(changed).expect("text");
        let changed = Slot::from_value(
            &parse_literal(&changed, &Table(&[SEALED])).expect("parses"),
        )
        .expect("a slot");
        prop_assert_eq!(keyring.read(&changed), Err(NotOpened::Forged(name)));
    }

    /// Law 144: a reseal under a new key changes the print of the slot, and
    /// the slot opens to the same content, whether the old key is live or
    /// expired.
    #[test]
    fn a_reseal_changes_the_sealed_bytes_and_not_the_content(
        old in prop::array::uniform32(any::<u8>()),
        new in prop::array::uniform32(any::<u8>()),
        nonces in (prop::array::uniform24(any::<u8>()), prop::array::uniform24(any::<u8>())),
        content in prop::collection::vec(any::<u8>(), 0..64),
        at in 0..120_u32,
    ) {
        let mut keyring = Keyring::new();
        let old = keyring.keep(SlotKey::from_bytes(secret(0, old)), minute(60)).expect("kept");
        let new = keyring.keep(SlotKey::from_bytes(secret(1, new)), minute(240)).expect("kept");
        let slot = live(&keyring, &old, minute(0)).seal(nonces.0, &content).expect("seals");
        let resealed = live(&keyring, &new, minute(at))
            .reseal(opener(&keyring, &old, minute(at)), nonces.1, sealed(&slot))
            .expect("reseals");
        prop_assert_ne!(print_literal(&resealed.to_value()), print_literal(&slot.to_value()));
        prop_assert_eq!(resealed.key(), &new);
        prop_assert_eq!(keyring.read(&resealed), Ok(Read::Open(content.clone())));
        prop_assert_eq!(keyring.read(&resealed), keyring.read(&slot));
    }
}

/// One drawn event: an item deposited in slots, each sealed under one of
/// three keys, or labelled.
#[derive(Debug, Clone)]
enum Draft {
    Deposited { item: u8, keys: Vec<u8> },
    Labelled { item: u8, label: u8 },
}

fn a_draft() -> impl Strategy<Value = Draft> {
    prop_oneof![
        3 => (0..3_u8, prop::collection::vec(0..3_u8, 1..4))
            .prop_map(|(item, keys)| Draft::Deposited { item, keys }),
        1 => (0..3_u8, 0..4_u8).prop_map(|(item, label)| Draft::Labelled { item, label }),
    ]
}

fn a_history() -> impl Strategy<Value = Vec<Draft>> {
    prop::collection::vec(a_draft(), 1..12)
}

/// The keys of a case: their secrets, kept in a keyring, live for ten
/// hours.
struct Keys {
    secrets: Vec<[u8; 32]>,
    names: Vec<Hash>,
    keyring: Keyring,
}

fn keys(drawn: [u8; 32]) -> Keys {
    let secrets: Vec<[u8; 32]> = (0..3).map(|index| secret(index, drawn)).collect();
    let mut keyring = Keyring::new();
    let names = secrets
        .iter()
        .map(|secret| {
            keyring
                .keep(SlotKey::from_bytes(*secret), minute(600))
                .expect("kept")
        })
        .collect();
    Keys {
        secrets,
        names,
        keyring,
    }
}

/// The content of the slot `at` of the event `minute`: text that no print
/// of the store holds in the clear.
fn content(minute: u32, at: usize) -> Vec<u8> {
    format!("secret-{minute}-{at}").into_bytes()
}

/// The events of `drafts`, a minute apart, all by `ada`, each slot sealed
/// under its key with a nonce of its own.
fn events(drafts: &[Draft], keys: &Keys) -> Vec<Deposit> {
    drafts
        .iter()
        .enumerate()
        .map(|(index, draft)| {
            let at = u32::try_from(index).expect("a short history");
            let actor = Actor::new("ada").expect("an actor");
            match draft {
                Draft::Deposited { item, keys: under } => Deposit {
                    item: Id(format!("i{item}")),
                    at: minute(at),
                    actor,
                    says: Says::Deposited(
                        under
                            .iter()
                            .enumerate()
                            .map(|(slot, key)| {
                                let mut nonce = [0; 24];
                                nonce[0] = u8::try_from(at).expect("a short history");
                                nonce[1] = u8::try_from(slot).expect("a few slots");
                                live(&keys.keyring, &keys.names[usize::from(*key)], minute(at))
                                    .seal(nonce, &content(at, slot))
                                    .expect("seals")
                            })
                            .collect(),
                    ),
                },
                Draft::Labelled { item, label } => Deposit {
                    item: Id(format!("i{item}")),
                    at: minute(at),
                    actor,
                    says: Says::Labelled(format!("label {label}")),
                },
            }
        })
        .collect()
}

/// A store of files with the history of `drafts`, and a copy of it.
fn written(scratch: &Scratch, drafts: &[Draft], keys: &Keys) -> (Store, Store) {
    let store = directory::<Deposit>(scratch, &Default::default());
    crate::store_laws::begin(&store, "deposits");
    store.append_all(events(drafts, keys)).expect("appends");
    let copy = directory::<Deposit>(scratch, &Default::default());
    copy_prints(&store, &copy);
    (store, copy)
}

/// Every slot of every event that `store` reads, with the name of its
/// object.
fn slots(store: &Store) -> Vec<(Hash, Slot)> {
    let dag = store.dag().expect("reads");
    dag.objects()
        .iter()
        .filter_map(|(name, object)| Some((name, object.event()?)))
        .flat_map(|(name, event)| {
            event
                .slots()
                .iter()
                .map(move |slot| (name.clone(), slot.clone()))
        })
        .collect()
}

/// The bytes of every file of `store`'s `objects/`.
fn files(store: &Store) -> Vec<(Hash, Vec<u8>)> {
    store
        .dag()
        .expect("reads")
        .objects()
        .keys()
        .map(|name| {
            let path = store.root().join(format!("objects/{}.py", name.as_str()));
            (
                name.clone(),
                std::fs::read(path).expect("a file of the store"),
            )
        })
        .collect()
}

proptest! {
    #![proptest_config(crate::common::cases::cases(32))]

    /// Law 143: after an erasure of a key, no reading of the holder
    /// recovers what the key sealed, and every other slot still opens. The
    /// erasure husks exactly the changes whose every slot is under the
    /// erased key, the husked files hold none of its boxes, and no file
    /// holds a content in the clear. The keyring refuses the key again and
    /// reads it as destroyed. The history keeps every name and its order,
    /// `verify` is clean in the handle and in a fresh one, and a second
    /// erasure husks nothing.
    #[test]
    fn after_an_erasure_no_reading_recovers_the_content(
        drafts in a_history(),
        drawn in prop::array::uniform32(any::<u8>()),
        erased in 0..3_usize,
    ) {
        let scratch = Scratch::new();
        let mut keys = keys(drawn);
        let (store, whole) = written(&scratch, &drafts, &keys);
        let name = keys.names[erased].clone();
        let under: BTreeSet<Hash> = slots(&whole)
            .into_iter()
            .filter(|(_, slot)| slot.key() == &name)
            .map(|(object, _)| object)
            .collect();
        let only: BTreeSet<Hash> = under
            .iter()
            .filter(|object| slots(&whole).iter().all(|(of, slot)| of != *object || slot.key() == &name))
            .cloned()
            .collect();
        let boxes: Vec<String> = slots(&whole)
            .into_iter()
            .filter(|(_, slot)| slot.key() == &name)
            .map(|(_, slot)| print_literal(&slot.to_value()))
            .collect();

        let husked = erase(&store, &mut keys.keyring, &name).expect("erases");
        prop_assert_eq!(husked.iter().cloned().collect::<BTreeSet<_>>(), only.clone());

        let fresh = Store::new(store.root(), Untrusted::none());
        for reader in [&store, &fresh] {
            for (object, slot) in slots(reader) {
                let read = keys.keyring.read(&slot).expect("reads");
                if slot.key() == &name {
                    prop_assert_eq!(read, Read::Closed(&name));
                } else {
                    prop_assert!(matches!(read, Read::Open(_)), "{:?} in {:?}", read, object);
                }
            }
            prop_assert!(reader.verify().is_empty(), "{:?}", reader.verify());
            let (after, before) = (reader.dag().expect("reads"), whole.dag().expect("reads"));
            prop_assert_eq!(
                after.objects().keys().collect::<Vec<_>>(),
                before.objects().keys().collect::<Vec<_>>()
            );
            prop_assert_eq!(after.tips(), before.tips());
            prop_assert_eq!(after.linearise().expect("orders"), before.linearise().expect("orders"));
        }
        for (object, bytes) in files(&store) {
            let text = String::from_utf8(bytes).expect("text");
            prop_assert!(!text.contains("secret-"), "{}", text);
            if only.contains(&object) {
                for sealed in &boxes {
                    prop_assert!(!text.contains(sealed.as_str()), "{}", text);
                }
            }
        }
        prop_assert!(matches!(
            keys.keyring.state(&name, minute(0)),
            Some(KeyState::Destroyed)
        ));
        prop_assert!(keys
            .keyring
            .keep(SlotKey::from_bytes(keys.secrets[erased]), minute(600))
            .is_err());
        prop_assert_eq!(erase(&store, &mut keys.keyring, &name).expect("erases"), Vec::<Hash>::new());
    }

    /// Law 145: a store whose changes an erasure husked folds as the store
    /// with them whole: the same registers by object name and the same
    /// tips, in the handle that erased and in a fresh one.
    #[test]
    fn a_husk_and_its_sealed_slots_fold_to_the_same_state(
        drafts in a_history(),
        drawn in prop::array::uniform32(any::<u8>()),
        erased in 0..3_usize,
    ) {
        let scratch = Scratch::new();
        let mut keys = keys(drawn);
        let (store, whole) = written(&scratch, &drafts, &keys);
        let name = keys.names[erased].clone();
        erase(&store, &mut keys.keyring, &name).expect("erases");
        let fresh = Store::new(store.root(), Untrusted::none());
        let folded = Registers::of(&whole.folded().expect("folds"));
        let tips = whole.dag().expect("reads").tips();
        for reader in [&store, &fresh] {
            prop_assert_eq!(&Registers::of(&reader.folded().expect("folds")), &folded);
            prop_assert_eq!(&reader.dag().expect("reads").tips(), &tips);
        }
    }
}

/// A fixed key, nonce and content, and the print of the slot that they
/// seal (SPEC §3, "A sealed slot"). A second implementation of the cipher
/// and of the derivation of the key computes the same print.
#[test]
fn a_fixed_seal_prints_its_fixed_box() {
    let mut keyring = Keyring::new();
    let name = keyring
        .keep(SlotKey::from_bytes([7; 32]), minute(60))
        .expect("kept");
    let slot = live(&keyring, &name, minute(0))
        .seal([9; 24], b"ada")
        .expect("seals");
    assert_eq!(
        print_literal(&slot.to_value()),
        "SealedSlot(\
         key='d4623abb3ca6d323ca284261919a0a125582599921d2ca725ac8160346e4f9ec', \
         nonce='090909090909090909090909090909090909090909090909', \
         box='c15b02e8b7f256f2514091c1ba233244081bcb')"
    );
}
