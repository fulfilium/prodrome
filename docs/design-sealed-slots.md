# Design: sealed slots

This note describes the design of the change. For what was implemented, see
`SPEC.md` (section 3, "A sealed slot", and laws 142 to 145).

## The problem

The store keeps husks (SPEC §3, "A husk"). A husk is a `Change` whose
sealed parts were dropped: each part that a schema sealed under a named key
is replaced by the name of the key. The store reads a husk, keeps it under
the name of the whole change, and never takes the whole back. The store
does not seal anything. The test schema `core/tests/schemas/letter.rs`
puts generated text in place of a cipher text, because the husk laws read
only which key sealed a part.

So an application that seals content writes the rest itself:

- a cipher, and the key that it seals one slot under;
- the lifetime of the key, after which the key seals nothing more;
- a reseal, which opens a slot under the old key and seals the same content
  under a new key, when the key turns over;
- an erasure, which destroys the key, so that the content becomes
  unreadable on every replica, and the history stays whole.

Each application writes these pieces a little differently, and none of them
depends on the application's schema. Issue #83 lists them as the last store
primitive.

## 1. What a slot is

A SLOT is a part of an event that holds content sealed under one key. The
crate `prodrome-slot` gives the type, and a schema puts it in its events
where it wants sealed content:

```rust
pub enum Slot {
    Sealed(Sealed), // the key's name, a nonce, and the cipher text
    Dropped(Hash),  // the key's name, and nothing that a key opens
}
```

`Sealed` has private fields. Only a seal and the parse of a print make one,
so no program can build a `Sealed` whose cipher text was not made by the
cipher. A slot prints as one of two constructors:

```
SealedSlot(key="<64 hex>", nonce="<48 hex>", box="<hex>")
DroppedSlot(key="<64 hex>")
```

A schema's vocabulary for wholes admits `SealedSlot`, and its husk
vocabulary admits `DroppedSlot` (the `Husks` of `Husking`). The crate gives
both constructors as values, so that a schema names them in its tables. A
husk's parse refuses a sealed slot, because the husk vocabulary does not
admit `SealedSlot`. A slot's key is its `Husking::Seal`.

A register of the schema reads the slot's key and not its content. Then a
whole and its husk write the same value, and the fold reads the husk where
it read the whole (law 71). A program that holds the key reads the content
from the event, through the keyring (section 3).

## 2. The key, its name, and the cipher

A SLOT KEY is 32 bytes that the host draws from its random source. The core
draws no random bits, as it draws none for a signing key (`sign::Secret`).
The crate derives two values from the 32 bytes, with SHA-256 and a distinct
prefix for each:

- the key's NAME: `sha256("prodrome slot name " || secret)`, in hex. The
  name is printed in every slot that the key seals, and in its husk.
- the CIPHER KEY: `sha256("prodrome slot cipher " || secret)`. Only the
  cipher reads it.

The cipher is XChaCha20-Poly1305, from the crate `chacha20poly1305` of the
RustCrypto project. The nonce is 24 bytes that the host draws for each seal.
The associated data is `"prodrome slot " || name`, so that a box sealed under
one key does not open under another key's name.

The reasons:

- The workspace depends on no authenticated cipher. `chacha20poly1305` is
  the one crate that this change adds. It is pure Rust, so the browser's
  build needs no C toolchain, as for `ed25519-dalek`. NCC Group reviewed it
  in 2020, and many programs use it. It brings `chacha20`, `poly1305` and
  `aead`, of the same project. Its other dependencies are already in the
  lock file, through `sha2`.
- XChaCha20 has a nonce of 192 bits. A nonce drawn at random then repeats
  under one key with negligible probability, also after billions of seals.
  So the host draws the nonce, and the core keeps no counter. A counter
  would be state between seals that two replicas could both hold.
- Poly1305 authenticates the box. A box that a party changed does not open:
  the read answers an error, and never other content.
- The derivation uses `sha2`, which the workspace already uses for every
  name. The input is 32 uniformly random bytes and the two prefixes differ,
  so the name and the cipher key are independent values, and the name tells
  a reader nothing about the cipher key. HKDF would add two crates (`hkdf`
  and `hmac`) for an input that is already uniform.
- The name is derived from the secret, and is not a label that the host
  chooses. Then one secret has one name, and a keyring cannot hold two
  secrets under one name.

A key seals any number of slots while it is live. Every key is independent.
No master key derives slot keys: a key that a master key derives is not
destroyed while the master key exists.

## 3. The keyring and the key's states

The KEYRING is the set of keys that one holder keeps. It is a value in
memory. The host stores its keys where it can destroy them, and builds the
keyring from them.

For a name that it has held, the keyring answers one state, at an instant
that the caller gives:

```rust
pub enum KeyState<'k> {
    Live(Live<'k>),       // before the key's end: it seals and opens
    Expired(Opener<'k>),  // at or after its end: it opens only
    Destroyed,            // its bytes are gone: it opens nothing
}
```

A key's LIFETIME is the instant `until` that the host gives when it keeps
the key. The keyring reads no clock. The state is a function of the
instant that the caller passes, as a fold is a function of its `at`.

Each operation takes the state that allows it:

- `Live::seal(nonce, content)` makes a sealed slot. Only a live key has
  `seal`, so no program seals under an expired or destroyed key.
- `Opener::open(sealed)` answers the content. A live key and an expired key
  both open, because a reseal must read what the old key sealed.
- A destroyed key has no value to call. The keyring holds only its name.

`Keyring::keep(key, until)` refuses a name that the keyring holds or
destroyed. So a destroyed key never comes back into a keyring.
`Keyring::destroy(name)` drops the secret, writes zeros over its bytes
(`zeroize`), and keeps the name as destroyed.

## 4. What a reader that lacks the key reads

`Keyring::read(slot)` answers one of two readings:

- `Read::Open(content)`, where the keyring keeps the slot's key, live or
  expired, and the slot is sealed;
- `Read::Closed(name)`, where the key is destroyed, the keyring never held
  it, or the slot is dropped.

A box that does not open under the kept key is an error, and not `Closed`:
the box was changed, and the reader must know.

A reader that lacks the key reads the name of the key, as for a husk. It
cannot tell an erased slot from a slot whose key it never held. This is the
same reading that law 71 gives a holder with no key.

## 5. What a reseal writes

`Live::reseal(from, nonce, sealed)` opens `sealed` with `from` and seals
the content under the live key. The program appends the new slot in a new
change, which supersedes the change that held the old slot. Nothing
rewrites the old change: its name is the hash of its print, and other
changes rest on it.

So a reseal adds a change, and the old cipher text stays in the history
under the old key. The key turns over in three steps:

1. Keep a new key.
2. Reseal each current slot of the old key under the new key, and append.
3. Erase the old key (section 6).

After step 3, the old cipher text is unreadable, and the content is
readable only under the new key.

## 6. What an erasure leaves

`erase(store, keyring, name)` does two things, in this order:

1. It destroys the key in the keyring. From this step on, no reading of
   this holder recovers the content.
2. It husks each change that the store holds whole, that holds a slot
   sealed under the key, and whose every slot is sealed under a key that
   the keyring does not keep. A change that also holds a slot under a kept
   key stays whole, because a husk drops every sealed part.

The order matters. A stop after step 1 leaves cipher text that no key of
this holder opens. A second `erase` husks it. A stop in step 2 leaves each
file whole or husked (law 75).

An erasure leaves a husk under each erased name, and never a gap. Every
name keeps its object, every parent stays, the heads and the order do not
change, and `verify` is clean (law 72). Every signature that covered a
whole vouches for its husk (law 77).

On a replicated history, the erasure is local to the holder. Each replica
keeps its own copies of the cipher text. The content is erased everywhere
exactly when every holder of the key has destroyed it. So a program that
gives a key to other holders must also tell each of them to destroy it.
The library does not move keys between holders, and does not move the
order to destroy a key. A replica that never held the key reads each slot
as `Closed` before and after the erasure. A replica that husks too saves the
space of the cipher text.

## 7. The laws

- Law 142: an open after a seal answers the content, while the key is
  kept, live or expired. A print and a parse of the slot, and a store's
  append and read, keep the slot.
- Law 143: after an erasure, no reading of the holder recovers the content,
  no file of the store holds the content, the keyring refuses to keep the
  key again, and `verify` is clean.
- Law 144: a reseal changes the slot's print, and the content that it
  opens to stays the same.
- Law 145: a store with the erased changes husked folds as the store with
  them whole: the same registers by object name and the same tips.

## 8. The case against

- An application can seal content itself. The store already keeps husks,
  and a schema that has sealed parts already reads them. The new crate adds
  a cipher to the dependencies of every program that uses `prodrome-core`.
  A program that depends on `prodrome-store` and not on `prodrome-core`
  does not pay for it.
- Crypto-shredding is only as good as the destruction of the key. A key
  that a backup, a swap file or a log holds is not destroyed. The library
  cannot see those copies. `zeroize` clears the bytes in the keyring's
  memory, and nothing else.
- The name of the key is public, in every slot and every husk. A reader
  learns which slots share a key, and when a key turns over. A schema that
  must hide this cannot use slots.
- A box shows the length of its content. A program that must hide the
  length pads the content before it seals it.

## 9. A smaller version

The smallest version is the cipher alone: `seal(key, nonce, content)` and
`open(key, sealed)`, with no keyring and no erasure. An application would
keep the lifetime and the erasure in its own code. This change keeps the
keyring, because the three states are the part that applications get wrong:
a seal under an expired key, or a key that comes back after its
destruction. It also keeps `erase`, because the order of its two steps is
the part that makes the content unreadable.
