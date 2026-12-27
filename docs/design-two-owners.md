# Design: two owners exchange objects

This note was written before the change was made. For what was implemented,
see `SPEC.md` (sections 3 and 5) and `CHANGELOG.md`.

The names in this note come from the specification. An *object* is one stored
record. Its *print* is its exact text, and its *name* is the SHA-256 hash of
that text. An object names its *parents*, the objects it rests on. The *tips*
of a set are the objects that no other object of the set rests on. A *root
key* is a public key that a reader trusts to say which keys belong to which
writers. A *husk* is what is left of an object after its keeper erased the
sealed parts of its content (SPEC section 3). It keeps the name of the whole
object, so its text does not hash to its name.

## The problem

[`guide-a-store-you-can-share-later.md`](guide-a-store-you-can-share-later.md)
lists two open parts. The library has no way to send objects from one owner's
program to another's, and it has no policy for a store with two owners.

The first program that needs both parts is a small chat between two people,
with no server that can read it or decide for them. The author of the chat
knows neither this library nor the page framework well. So the design must be
small, and it must be hard to use wrongly. This note calls the program "the
chat", and the two people `ada` and `bo`.

## The answer in short

- An exchange is the union of two sets of prints. The library already has the
  two values that an exchange needs: the tips that a side holds, and the
  prints that the other side lacks.
- The library needs no new policy. The chat reads one set of objects twice,
  once with ada's root key and once with bo's. Each reading holds what that
  person's word binds.
- The chat's first transport is a small relay that stores sealed messages
  which it cannot read.
- A side sends a stranger only what the stranger can check: the objects that are
  whole and that rest on no husk. It names the rest beside them.
- Two small changes to the page's exports make the chat safe and keep its
  messages small. A third change serves a native program, when one needs it.

We wrote the exchange and the reading of the chat in 53 lines of JavaScript,
and we ran them against the page module that this repository builds. The
section "The chat's own code" shows the lines.

## 1. What an exchange means

A store means a set of objects that is closed under parents. The exchange of
two stores `A` and `B` means their join, `A ∪ B`. The union of two closed sets
is closed, so the result is a store.

A transport carries a set of prints, and nothing else. The following laws of
SPEC section 9 already state this:

- Law 33: a reading is a function of the set of objects. It does not depend
  on their order, on repeats, or on how they were divided into parts.
- Law 35: a sync is the join, and a second sync takes nothing.
- Law 44: what a set of prints leaves out is each name that is no object
  there, with exactly the objects that rest on it. The rest reads as if the
  left-out prints were not there.

Together they give the statement that this design uses:

> Let `S` be the prints that a side holds, and let `P₁ … Pₙ` be the parts that
> arrive, in any order, with repeats, and with prints that are no objects. The
> side reads the largest closed set in `S ∪ P₁ ∪ … ∪ Pₙ`. When `S` is closed,
> and the parts together hold each print of the other side's *sendable part*
> and no other object, that set is `S` joined with that part. When the other
> side holds no husk, its sendable part is all that it holds, and the set is
> the join of the two stores.

So a transport needs no order, may repeat, and may stop anywhere. It can be a
cable, a relay, a file on a stick, or a picture of a code.

### What a side sends when it holds a husk

A stranger computes the name of each text that arrives. The text of a husk
gives another name, so a stranger cannot take a husk, or anything that rests on
it. Only a replica that reads its own keeper takes one (`Sender::Keeper`).

The *sendable part* of a store is the set of its objects that are whole and
whose ancestors are all whole. It is closed under parents. It is also exactly
the set that a stranger reads from the store's texts (law 44), so a side that
sends it sends everything that can arrive, and nothing that cannot. We call the
other objects of the store *unsendable*: the husks, and each object that rests
on one.

A side sends its sendable part, and names its unsendable objects beside it.
When ada holds `A` and bo holds `B`, and `G` gives the sendable part, ada ends
with `A ∪ G(B)` and bo ends with `B ∪ G(A)`. The two sets can differ, because
an erasure is local. A name that a side holds already keeps its print, so a
husk never takes the place of a whole object, and a whole object that arrives
does not restore what the side erased (law 73).

The names of the unsendable objects are needed for two reasons:

- *The exchange must end.* Suppose that ada erased a part of an object that bo
  holds whole. If ada does not say that she holds that name, bo sends the
  object again after each message, and ada ignores it each time. When each side
  has such an object, the two sides answer each other without end.
- *The person must be told.* Bo's program can say that ada holds objects which
  will not arrive, because something beneath them was erased.

This has three costs. The list has one name for each object that rests on a
husk, and not only one for each husk. Those objects never reach bo from ada,
even when their own text is whole. And bo learns their names: a person who
guesses the exact text of an object can check the guess against its name.

We also considered an exchange that is defined only for stores with no husk,
where the function refuses the others. We rejected it, because one erasure
would then stop a program from sending anything more.

### What a transport is not trusted for

| Question | Who answers it |
|---|---|
| Are these the bytes that were written? | The name, which is their hash. |
| Who wrote them? | A signature, with a root key of the reader (SPEC section 5). |
| Did everything arrive? | Nobody proves it. The parents show a gap *beneath* an object. They do not show a missing object that nothing rests on. |
| Is this the newest state? | Nobody proves it. A transport can deliver old messages. |
| Who sent this message? | The transport cannot be believed. The seal of the envelope answers it (section 4). |
| Who else can read it? | The transport cannot be believed. The seal of the envelope decides it. |

A side does learn one thing about delivery. Each message states what its
sender holds. So ada sees which of her objects bo's program has not reported.
She cannot tell whether bo is away, or whether the relay withholds them.

### What is left for the library to define

Two functions are left. For a store with no husk, both exist:

- `hold(mine)`: the names that cover what this side holds. They are the tips of
  the sendable part, and the name of each unsendable object. With no husk, they
  are the tips of the store: `tips` on a page, and `Replica::tips` in Rust.
- `lack(mine, theirs)`: the prints of the sendable part of `mine` that are not
  beneath a name in `theirs`. This is `since` on a page (stage 1). With no
  husk, it is also `Since::Tips` in Rust. With a husk, `Since::Tips` answers
  the unsendable objects too, which is right only for a replica that reads
  its own keeper (law 74).

`lack` is antitone in `theirs`: when the other side holds more, there is less
to send. This makes every mistake about `theirs` safe in one direction. An old
or lost report makes a side send objects again, and the join ignores them. A
false report hides objects only from the peer that made it. `since` passes
over a tip that this side does not hold, so an unknown name removes nothing
from the answer.

A name in `hold` speaks for everything beneath it. `hold` must therefore name
only objects of the closed part of what a side holds. The page's `tips` does
that: it reads the largest closed set and reports the rest as `excluded`. So a
side that waits for a parent does not claim the object above the gap, and the
other side sends the parent again.

The tips of the *whole* store are not enough when it holds a husk. Bo does not
have ada's husk, so he passes over a tip that is a husk or that rests on one.
He then learns nothing about the objects beneath it, and sends them again after
each message.

A message holds these values:

```text
{ hold: [name, …], unsendable: [name, …], prints: [text, …] }
```

`hold` lists the tips of the sendable part. `unsendable` lists the other names,
and it is empty when the sender holds no husk. The receiver takes the two lists
together as `theirs`. This is the form that a page can build from `since`, and
that section 5 uses. The letter of stage 3 has a better form, which
[`design-exchange.md`](design-exchange.md) describes: its report names the
objects that both sides hold.

One form is enough, because each message is a report, a request and an answer
at once. A side sends a message when it opens, when it writes, and when a
message that it heard gave it news. "News" means that the message added a
print, or that its names show that the sender lacks something. When each side
holds the sendable part of the other, neither side has news, so the exchange
ends: each object that a side could send is beneath a name that the other side
listed. A side always reaches this state when the messages arrive, because its
set only grows. Two sides with the same set and no husk are one case of it.

The rule of "news" has a fault that stage 3 corrects. Let ada's answer to bo be
lost. Bo sends his objects again. They are no news to ada, so she does not
answer, and bo cannot learn that they arrived. In stage 3, a report says what
both sides hold, and a side answers until the report of the other shows that it
knows everything.

A message comes from a stranger, and so do its two lists of names. The program
reads the whole message once, where it opens it. A message in which `hold` or
`unsendable` is not a list of names, or `prints` is not a list of texts, is not
heard: it changes neither what the side holds nor what it knows of the other
side. Without this check, one bad `hold` makes `since` refuse, and the side can
answer nothing until a good message arrives. A text must also be well-formed
Unicode. Our trial found that the page constructor of 0.14.0 refused a whole
list in which one text has half of a surrogate pair, so a program that kept
such a text could never open its store again. Since stage 1, such a text is one
more text that is no object.

The message holds texts, and it holds no name for them. The receiver computes
each name. A name that a stranger states beside a text is a claim that every
receiver must check, and a receiver that forgets the check is wrong. Our trial
found two faults of this kind in the page constructor of 0.14.0, which took
`{hash, text}` from a stranger:

- One row whose `hash` is not a name made every reading of the replica fail.
- A false row, with the name of a true object and other text, hid the true
  row that followed it. Everything that rests on the object was then left out.

Stage 1 removed both faults, because it removed the claim.

## 2. Who owns what

We compared three answers to the question "whose word binds in a store of
two?".

### The three answers

**A. Each person's events bind for what that person wrote.** Each reader names
the root keys that they trust. The policy `Proven` (`dag/src/policy.rs:82`)
lets an object bind only when a signature proves its writer under those roots.
Any other object is a suggestion: the store keeps it and shows it, and it
changes no confirmed value.

**B. An event binds when both people have signed it.** The library has no such
standing. Its `Proof` answers for one writer, and not for a set of writers.

**C. The store names its owners in an object that both signed.** The library
has no such object. A policy would read it to learn the roots.

| | A. Each for their own | B. Both sign | C. Owners in the store |
|---|---|---|---|
| Before the other answers | Ada sees her own messages at once. | Ada's message waits as a suggestion until bo's program signs it. | Nothing binds until both have signed the first object. |
| Can one lock the other out? | No. Each reading counts one root. | Yes. A silent side stops everything new. | It depends on the rule for a change of owners. |
| One person loses their root key | They meet again and give a new root. | Nothing binds any more. | The rule for a change must allow it, or the store stops. |
| A person's key is stolen | A new root registers the old key and revokes it. | The thief can sign, and can also refuse. | The thief can also change the owners. |
| One person leaves | They stop. The other reads and writes on. | Nothing new binds. | An owner must be removed. |
| A third person | Each reader adds a root to their own list. | Three must sign, or a quorum is needed. | The owners must agree on the change. |

**We choose A.** A message is the word of one person, so B gives it a meaning
that a message does not have. B suits an agreement that two people make. An
application can show an agreement with A: each person writes their own assent,
and the program shows the agreement when both readings hold one.

C moves authority into the replicated set. The authors of Keyhive and of
Matrix report what is hard there. Two owners can remove each other at the same
time, and neither removal is first. A consensus could put them in an order,
and the authors of Keyhive
[consider consensus "a last resort"](https://www.inkandswitch.com/keyhive/notebook/). Matrix's rooms had
[state resets](https://matrix.org/blog/2025/08/project-hydra-improving-state-res/),
in which the merge of two histories restored an old state, and
[room version 12](https://spec.matrix.org/latest/rooms/v12/) gives the creators
of a room a power that nobody can take away. Two people who already trust each
other do not need to solve this problem. Each reader holds the other's root,
and no object in the store can change what a reader holds.

### One reading for each person

The shape is: one set of objects, and one reading for each root.

```text
said(objects, root) = the readings of objects under Proven with roots = {root}
talk(objects)       = said(objects, ada's root) and said(objects, bo's root), in one order
```

The order is by time, then by the name of the object, then by the root. Both
sides hold these three values, so they show two messages of one time in the
same order.

The chat labels a message with the *root* that it was read under. It does not
use the `actor` field, which a writer chooses freely.

**It suffices, and it needs no change to a policy.** We checked these cases
against the built module, with generated keys:

| What bo does | Read under ada's root | Read under bo's root |
|---|---|---|
| Writes to ada's message, with his own key | Ada's text, unchanged | The new text, as bo's word |
| Registers a new key for ada's actor name, and writes with it | Nothing new | The false message, as bo's word |
| Revokes ada's key | Ada's text, unchanged | Bo's texts |

A key object counts only when a root of the reader signed it. So bo can say
anything, but only in his own name, and he cannot remove ada's word.

**The mistake to avoid** is one reading with both roots in one list. `Proven`
does not tie a root to a writer: each root in the list can register and revoke
any key, for any actor (`dag/src/sign.rs:96`). With both roots in one list, the
same trial shows bo's text on ada's message, shows the false message as ada's,
and loses ada's messages when bo revokes her key. The function `said` in the
chat takes one root and not a list, so the chat cannot make this mistake.

We considered a new policy in which each root speaks for one actor only. The
trial showed that two readings give the same result, so the policy would be a
second way to express what the library expresses already.

### What each event in a person's life does

- **A new device.** The person's root registers the device's key. The other
  person does nothing, because they read by the root.
- **A lost device.** The root writes a `KeyRevoked` whose `deps` are the tips
  that it holds. The signatures beneath those tips stay proven, and later ones
  do not. A message that the device signed and never sent is therefore not
  proven when it arrives.
- **A lost root.** The two people meet again. The person gives a new root, and
  the other person puts it in the place of the old one. The new root registers
  the earlier keys, so the earlier messages stay proven.
- **A stolen root.** The same, and the new root also revokes the stolen key,
  with `deps` as above. In our trial, the reading by the new root kept the old
  message, did not show the thief's message, and showed the new one. Until the
  two meet, the thief speaks for the person.
- **One person leaves.** They stop sending. The other keeps every object that
  arrived. No program can take it back: an erasure is local
  ([`design-sealed-slots.md`](design-sealed-slots.md)).
- **A third person joins.** A store is closed under parents, so whoever holds
  a late object can ask for all that it rests on. We therefore advise a new
  store for each group of people, as the guide does. The reading needs only a
  third root.

### What a reading cannot say

- The time of a message is what its writer states. The chat sorts by it, and
  a person can state a false time.
- Two messages do not rest on each other. So no reader can see that a sender
  withheld one of their own messages.
- A signature holds no time. A thief of a key can write a message that looks
  old. The revocation refuses it when its `deps` do not reach it.

## 3. How two people meet

Two people hold each other's root keys when each program received the other's
root through a channel that both people trust. No object in the store can do
this for them.

**In one room.**

1. Ada's program makes the store. It writes the genesis, the first object,
   which every other object rests on. It makes ada's key, registers it, and
   signs the registration.
2. Ada's program shows an *invite* as a picture of a code. The invite holds
   those three prints, the address of the mailbox, and a random secret that
   seals the messages. In our trial the three prints were 584 bytes, so the
   invite fits in one picture.
3. Bo's program reads the invite. It takes ada's root from it, makes bo's key,
   registers it in the same store, and signs the registration.
4. Bo's program shows its root key as a second picture, and ada's program
   reads it.

Step 4 is necessary. A person who photographs the invite can answer in bo's
place. If bo's root arrives only through the relay, the two people must
compare it, for example by reading a short form of it aloud.

**Over another channel.** The invite is a link. Whoever reads the channel can
read the messages, because the link holds the secret. The two people compare
both roots over a call.

Each program keeps the other's root in its own settings, beside its secret
key. It does not keep the root in the store. The program holds this authority;
it does not look it up.

### What the other person can see

A holder of a part of a store reads the following as clear text, also when the
content is in a sealed slot:

- the label and the nonce of the genesis;
- every actor name, public key, registration and revocation;
- every entity's key, here the random name of each message;
- the time that each writer stated, and the times show when a person is awake;
- the number and the sizes of the objects, and what rests on what;
- each device that a person registered.

So the chat does the following:

- It makes a new store for each pair of people, and a new root key for each
  store. Then two people who compare stores cannot join them by a key.
- It leaves the label of the genesis empty.
- It uses the letter `k` and the public key as the actor name. The two names
  are then different without an agreement, and they tell nothing new. The
  letter is needed, because an actor name must start with one. A person's
  readable name is an ordinary message.
- It uses a random name for each message.

A signature is a proof that anyone can check. A person who holds a message can
show a third person that ada wrote it. A chat in which a message can be denied
needs another design.

## 4. What carries it

We read the documentation of each option on 2026-12-23. The links point to the
pages. "Both away" is the case in which the two people are never online at the
same time.

| | What runs where | Who pays | What an onlooker learns | Both away |
|---|---|---|---|---|
| **A relay that stores sealed messages** | One small service that appends to a mailbox and reads from it | Whoever runs the service | The relay sees addresses, times, sizes, and that two parties use one pair of mailboxes | Works, while the relay keeps the messages |
| **WebRTC between two browsers** | Both browsers, a signaling channel, a STUN server, and often a TURN relay | Whoever runs signaling and TURN | Each peer learns the other's address. TURN sees addresses, times and sizes. | Does not work |
| **Nostr relays** | Relays that others run, over WebSocket | The relay's operator, or the user where the relay charges | With gift wraps: the recipient's key, the kind, a time, and the size | Works, if a relay keeps the events. None must. |
| **iroh** | Both programs, with relays that help them connect | The relay's operator | A relay sees addresses, times and sizes. A lookup service sees the endpoint's key and its home relay. | Does not work by itself |
| **A shared folder** | A sync program on both computers, or a store of files that both can open | The users, or the provider | The provider sees the files, unless they are sealed | Works only when a third machine holds the folder |

### Details of each

**A relay that stores what it cannot read.** The messaging standard MLS
describes such a service. Its
[architecture, RFC 9750](https://www.rfc-editor.org/rfc/rfc9750), describes a
delivery service that cannot recover the group's key, and that can still
refuse to relay messages. The
[SimpleX queue protocol](https://github.com/simplex-chat/simplexmq/blob/stable/protocol/simplex-messaging.md)
is an example: a queue has one direction, the sender and the recipient use
different addresses, blocks have a fixed size, and a server keeps a message
for a limited time. Web Push
([RFC 8030](https://www.rfc-editor.org/rfc/rfc8030)) can wake a page. It need
not carry more than 4096 octets, so it is not the transport.

**WebRTC.** These things still need a server:

- *Signaling.* The two browsers must exchange an offer, an answer and
  candidates before they connect.
  [WebRTC specifies no transport for them](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Signaling_and_video_calling).
  Two people in one room can show each other pictures. In every other case, a
  server carries the text, and it is needed again for each new connection.
- *STUN.* A browser behind a router
  [asks a STUN server for its public address](https://developer.mozilla.org/en-US/docs/Web/API/WebRTC_API/Protocols).
- *TURN.* When no direct path exists, a TURN server carries every byte.
  [Most applications need one](https://webrtc.org/getting-started/turn-server).
  Its operator pays for the traffic, and
  [its users authenticate](https://www.rfc-editor.org/rfc/rfc8656).

The data itself is encrypted between the browsers.

**Nostr.** A relay takes signed events over WebSocket
([NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md)). We found no NIP that
obliges a relay to keep an ordinary event. A relay can state a maximum size
and a fee ([NIP-11](https://github.com/nostr-protocol/nips/blob/master/11.md)).
[NIP-59](https://github.com/nostr-protocol/nips/blob/master/59.md) hides the
sender of a private message with a one-time key, and permits a relay not to
store such events. The encryption in
[NIP-44](https://github.com/nostr-protocol/nips/blob/master/44.md) has no
forward secrecy. Nostr signs on another curve, so each person needs a second
key. A Nostr relay is thus a public case of the first option, with
more rules.

**iroh.** An endpoint is named by an Ed25519 public key.
[The relays](https://docs.iroh.computer/concepts/relays) carry encrypted
traffic and store no application data. In a browser,
[every connection goes through a relay](https://docs.iroh.computer/languages/wasm-browser).
The company's
[public relays](https://docs.iroh.computer/iroh-services/relays/public) are
free, have rate limits, and are for development. Its
[pricing page](https://www.iroh.computer/pricing) lists paid ones. Iroh suits
two native programs that are online together.

**A shared folder.** A page can open a folder only
[in some browsers, and after the user acts](https://developer.mozilla.org/en-US/docs/Web/API/Window/showDirectoryPicker).
Syncthing
[needs both devices online at the same time](https://docs.syncthing.net/users/faq.html).
A third,
[untrusted device](https://docs.syncthing.net/specs/untrusted.html) can hold
encrypted copies; the feature is in beta. This library's files suit such a
folder well, because an object's file never changes. It suits two people with
computers. It does not suit two telephones.

### The first transport of the chat

**The chat should use a relay that stores sealed messages.** It is the only
option in the table that works in a telephone's browser, works when the two
people are never online together, and needs no second key. It is also the smallest: the
service appends a message to a mailbox, and reads the messages of a mailbox
after a position.

- There is one mailbox for each direction. Its address is random and comes
  from the invite.
- The program seals each message with an authenticated cipher of the browser's
  WebCrypto, under the secret of the invite. It uses a different key for each
  direction, and it pads the size. A message that does not open is dropped
  before it is parsed.
- The relay may lose or delete a message. The next `hold` of the peer shows
  what is missing, and the sender sends it again. So the relay can keep
  messages for a limited time.
- The relay can withhold messages for ever. It cannot write one, change one,
  or read one.

This has one cost that the chat must state to its users. The secret does not
change, so it has no forward secrecy: whoever obtains it can read every sealed
message that they recorded. A later version of the envelope can change the
secret, and the objects do not change with it.

WebRTC can be added later for speed. It then carries the same messages. The
first meeting can carry one as a picture, and a file can carry one too. The
library depends on none of these.

## 5. What it costs to get wrong

"A page" means the exports in `wasm/`, and "native" means the Rust crates. The
times are of one run on generated data, on the machine that ran the trial.

| The fault | What bounds it today, and where | What is not bounded |
|---|---|---|
| **Replay.** A transport delivers a message again, or an old one. | The union ignores a print that is held (law 35). An old `hold` makes a side send again, and nothing else. | The traffic. The application limits how often it answers. |
| **A flood** of objects that verify and mean nothing. | `Proven` keeps them out of every confirmed reading. A stranger cannot open the envelope (section 4). | The library limits neither the number nor the total size. 10,000 such objects took 0.15 s to open and changed no reading. They made `hold` 670 KB, because each one is a tip. |
| **A withheld object.** | *Page:* the object and what rests on it wait in `excluded`, and all else reads (law 44). In our trial, 1 of 14 objects waited. *Native, a store on disk:* `EventStore::admit` judges each unit alone and answers `Missing` (`store/src/store/admit.rs:84`). *Native, `receive`:* the whole call is refused and nothing is taken (`store/src/store/memory.rs:611`). | A native replica in memory has no call that takes the rest. Stage 3 is for it. A message that nothing rests on can be missing without a sign. |
| **A very large print.** | The depth of a print is at most 128 (`MAX_DEPTH`, `data/src/literal.rs:680`). | Its length. A print of 10 MB took 0.17 s to open. The application limits the bytes of a message before it parses it. |
| **A message that is no message**, such as one whose `hold` is not a list of names. | The program reads the message once, where it opens it, and does not hear a bad one (section 1). | Nothing more is needed. |
| **An erased object** on one side. | The side sends its sendable part and names the rest, so the exchange ends (section 1). | The number of names in `unsendable`. |
| **A second genesis** from the peer. | A store whose handle names no genesis takes nothing of it: `receive` answers an error, and `admit` answers `Why::SecondHistory` (law 284). `Dag::grow` takes it. The chat names its genesis in each append, so it still writes into its own history. | Nothing more is needed. |

Two of these need a rule in the chat:

- **The limit on bytes applies to a whole message, before it is opened.** A
  message over the limit is not heard, and the program tells the user. If a
  program took a message and dropped one print from it, its `hold` would lack
  that print for ever, and the peer would send it again after each message. A
  sender divides a long list of prints into several messages. Any division is
  correct (law 33).
- **A known peer who floods is dropped by the person.** The program stops
  reading their mailbox. If it only deleted the objects, the peer's program
  would send them again.

We do not propose a limit in the library now. A limit is a decision of a
program about its own memory, and a limit inside `receive` would make the
result of a join depend on the order in which the parts arrive.

## The chat's own code

These lines are the exchange, the writing and the reading of the chat. They
use the interface after stage 1: the constructor takes texts, and `since`
answers `hold`, `unsendable` and the objects as `{hash, text}`, the form that
`append` and `sign` answer today.

```js
const CHAT =
  "Schema(key='message', events=(Event(name='Said', fields=(" +
  "Field(name='message', type=Text()), Field(name='at', type=Instant()), " +
  "Field(name='actor', type=Text()), Field(name='text', type=Text()))),), registers=(" +
  "Register(name='at', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='at'),)), " +
  "Register(name='text', order=Discrete(), inflationary=False, writes=(Write(event='Said', field='text'),))))";
const open = prints => new Declared(CHAT, JSON.stringify([...prints]));
const texts = objects => objects.map(object => object.text);
const tips = mine => JSON.parse(open(mine).tips()).tips;
const quoted = text => "'" + text.replace(/[\\']/g, c => "\\" + c).replace(/\n/g, "\\n") + "'";

// Exchange. A side is { mine: the prints it holds, theirs: the names the other last listed }.
const isName = x => typeof x === "string" && /^[0-9a-f]{64}$/.test(x);
const isPrint = x => typeof x === "string" && x.isWellFormed();
const areAll = (is, x) => Array.isArray(x) && x.every(is);
const opened = text => {
  try {
    const { hold, unsendable, prints } = JSON.parse(text);
    return areAll(isName, hold) && areAll(isName, unsendable) && areAll(isPrint, prints)
      ? [{ hold, unsendable, prints }] : [];
  } catch { return []; }
};
const tell = ({ mine, theirs }) => {
  const { hold, unsendable, since } = JSON.parse(open(mine).since(JSON.stringify(theirs)));
  return { hold, unsendable, prints: texts(since) };
};
const hear = ({ mine }, { hold, unsendable, prints }) =>
  ({ mine: new Set([...mine, ...prints]), theirs: [...hold, ...unsendable] });
const turn = (side, text) => {
  const next = opened(text).reduce(hear, side), answer = tell(next);
  const news = next.mine.size > side.mine.size || answer.prints.length > 0;
  return { side: next, post: next !== side && news ? [answer] : [] };
};

// Writing. Each made object joins what the side holds.
const sign = (mine, secret, name) =>
  new Set([...mine, ...texts(JSON.parse(open(mine).sign(secret, name)).objects)]);
const enter = (genesis, secret) => {
  const [name] = tips(new Set([genesis]));
  const key = Declared.public_key(secret);
  const mine = new Set([genesis, `KeyAdded(genesis='${name}', actor='k${key}', key='${key}')`]);
  return sign(mine, secret, tips(mine)[0]);
};
const say = (mine, { genesis, secret, at, text }) => {
  const actor = `k${Declared.public_key(secret)}`;
  const event = `Said(message='${crypto.randomUUID()}', at=${at}, actor='${actor}', text=${quoted(text)})`;
  const made = JSON.parse(open(mine).append(event, genesis));
  return sign(new Set([...mine, ...texts(made.objects)]), secret, made.hash);
};

// Reading. One reading for each person: a person is one root key.
const said = (mine, root) =>
  JSON.parse(open(mine).readings(undefined, JSON.stringify({ untrusted: [], roots: [root] }))).readings
    .filter(({ registers }) => registers.text.length > 0)
    .map(({ registers }) => ({
      root, name: registers.at[0].hash, at: registers.at[0].value, text: registers.text[0].value }));
const place = ({ at, name, root }) => [at, name, root].join(" ");
const talk = (mine, roots) =>
  roots.flatMap(root => said(mine, root)).sort((a, b) => (place(a) < place(b) ? -1 : 1));
```

A program with a mailbox then does three things. It sends `tell(side)` when it
opens and after each `say`, as JSON. For each text that arrives, it takes
`turn`, keeps `side`, and sends each message in `post`. To show the talk, it calls
`talk(side.mine, roots)`, where `roots` holds ada's root and bo's root.

The chat's schema has no sealed part, so its stores hold no husk, and a set of
texts is enough for `mine`. A program that holds husks keeps a map from name to
print instead. It computes the name of each text that arrives, for example with
the browser's SHA-256, and ignores a text whose name it holds. It opens its own
map with `fromKeeper`.

**What we ran.** Before stage 1, we gave the lines a class of ten lines that
puts stage 1 in front of the module of 0.14.0, and we checked:

- The two sides show the same talk, and nothing is left to send.
- A message that is cut, with a print that is no object in it, shows nothing
  false. The next exchange completes it.
- In 150 generated runs, a transport lost, repeated and reordered messages, and
  dropped prints from them. Then both sides opened again on a transport that
  delivers. In each run both sides showed the same talk, and the exchange ended
  after at most 4 messages.
- The cases in the tables of sections 2 and 5.
- 25 messages that are no messages, such as a `hold` with a name in upper case
  and a print with half of a surrogate pair. None is heard, and the next good
  message is.
- Two sides that each wrote six messages of one time. Both show one order.
  With the sort by time alone, their orders differ.

The page module has no schema with sealed parts. We therefore ran the exchange
with husks as a Rust program, over `Dag` and the test schema of
`core/tests/schemas/letter.rs`. Each run writes, signs, erases, loses and
repeats at random. Then both sides open again on a transport that delivers. We
count a run as endless when it passes 60 messages.

| Endless runs | `since` of 0.14.0 | The sendable part, with the unsendable names left out | This design |
|---|---|---|---|
| No husk | 0 of 20,000 | 0 of 20,000 | 0 of 20,000 |
| A husk on one side | 2,020 of 18,253 | 0 of 18,253 | 0 of 18,253 |
| A husk on each side | 8,005 of 16,599 | 560 of 16,612 | 0 of 16,606 |

In every run of the last column, each side ended with all that it held before
the last opening, under its own prints, and with the whole sendable part of the
other side. The exchange took at most 4 messages. In each of these runs we also
checked the third law of stage 1, before the last opening and in both
directions.

**What the sketch shows about the interface.**

- The chat needs no name of its own making. `tips` of a set with one new
  object is the name of that object, so the module needs no call that hashes.
- `quoted` writes a text as a print. The chat must do it by hand, because
  `append` takes an event as text. This is a place for a mistake, but the
  mistake is safe: a wrong text is refused, and only the writer's own text goes
  through it. We leave it out of the stages, because it does not concern the
  exchange.
- `open` reads all prints for each question. A program with many messages keeps
  one replica open and makes a new one when the set grows.

## 6. The stages

Each stage is one pull request, with its laws in SPEC section 9 and its entry
in `CHANGELOG.md`. The numbers of the laws are given when each one lands.

### Stage 1: a page takes a stranger's prints without names

This stage is done (SPEC laws 263 and 264).

The stranger's constructors (`new Declared(schema, prints)` and the same for
each typed schema) take a JSON list of texts, and compute each name.

`since(theirs)` answers what a side tells a stranger who holds `theirs`:

- `hold`: the tips of the sendable part;
- `unsendable`: the name of each husk, and of each object that rests on one;
- `since`: the objects of the sendable part that are not beneath a name in
  `theirs`, each as `{hash, text}`, in causal order;
- `excluded`, as before.

So `since` changed what it answers for a history with a husk: in 0.14.0 it
named the husk and what rests on it among the objects to send. `Dag::husks` and
`Dag::above` give the unsendable part, and one function of the `dag` crate,
`Dag::lack`, computes the three values. The exchange of stage 3 uses it. `tips` did
not change. For a history with no husk, `hold` is its `tips`.

`fromKeeper` keeps its rows
`{hash, text, refused}`, because a keeper of record can send a husk (an object
whose content was dropped), whose name is not the hash of its text, and can
report what it refused.

It is useful by itself: each page that reads files or messages from outside
loses the two faults of section 1, and a page that holds husks can send to a
stranger.

1. *Meaning.* A stranger's sending is a set of texts.
2. *Already there.* The name is a function of the text, so the row states it
   twice.
3. *Law.* For any list of texts, a replica opened on it answers as one opened
   on any reordering of it with repeats. A text that is no object changes no
   reading. For any two stores `A` and `B`, husks included, the objects that
   `A` answers to the names that `B` lists (`hold` and `unsendable` together),
   joined to `B`, give `B` joined with the sendable part of `A`. When `A` holds
   no husk, that is the union. When each side holds the sendable part of the
   other, neither answer has an object. It is not enough that `B` holds the
   sendable part of `A`: let `A` hold `g` and `x`, and let `B` hold `g`, `x`
   and an object `y` that rests on `x`. `B` lists `y`, which `A` does not
   hold, so `A` sends `g` and `x` again. The next message of `B` gives `y` to
   `A`, and then `A` sends nothing.
4. *By construction.* A stranger cannot state a false name, because there is
   no place for one. A husk from a stranger cannot be believed, for the same
   reason.
5. *What goes.* The field `hash` in a stranger's rows, its check, and the two
   faults. The callers' map from names to texts after `since` goes too.

The exchange of two sides took at most 4 messages when neither side held an
object that waits for a parent. A test with many more cases found runs with
waiting objects on both sides that take 5 messages. They end too.

It changes a public call of the page's module, so it has an entry in
`docs/UPGRADING.md`: a caller sends `rows.map(row => row.text)`, and a caller
whose rows hold `refused` uses `fromKeeper`. A caller that sends a husk to a
replica of the same keeper reads its own rows for the names in `unsendable`.

### Stage 2: a page writes a snapshot

This stage is done (SPEC law 265).

`snapshot(genesis)` on the page writes a `Snapshot`, the stored object that
names the tips of one genesis. It answers `{hash, objects}`, as `append` and
`sign` do, and `objects` is empty where nothing is new since the last
snapshot. The page and the store on disk call one function, which calls
`attest` (`store/src/snapshot.rs`). A program in Rust with a replica in memory
calls `MemoryStore::snapshot`. The program decides when to write one.

The chat needs it because each `Signed` object is a tip. In our trial, 40
signed messages gave 41 tips, so `hold` grew by one name for each message.
After one snapshot there was 1 tip, and every reading was the same.

1. *Meaning.* A name for a whole closed set, so that `hold` is short.
2. *Already there.* `Snapshot` and `attest` exist, and no new stored form is
   needed.
3. *Law.* After `snapshot(g)`, the objects of `g` have one tip, and no reading
   changes. A second call writes nothing. With no husk in the history of `g`,
   `hold` then has one name for `g`.
4. *By construction.* `attest` computes the tips. The caller names only the
   genesis.
5. *What goes.* The growth of `hold`, and the need for another form of "what I
   hold", such as a filter or a sketch of the set.

A caller could expect a snapshot to shorten every list. Three cases differ:

- **A husk.** A snapshot over a husk rests on the husk. So it is unsendable,
  and `hold` is not shorter. `unsendable` also lists the snapshot.
- **A gap.** An object rests on a snapshot only if its writer names the
  snapshot, as a signature of it does, or a revocation over the tips. A chat's
  messages do not. So where a side lacks an object beneath a snapshot, the
  snapshot waits, and no message waits with it.
- **Two snapshots written apart.** Let ada and bo each write a snapshot before
  either hears the other's, over two different sets. After the exchange, both
  snapshots are tips, so `hold` has two names, one for each. The next snapshot
  rests on both, and `hold` has one name again. If both wrote over the same
  set, they wrote the same text, which is one object.

### Stage 3: two programs exchange a store

This stage is done for Rust (SPEC laws 269 to 276, 279 to 281, and 285).
[`design-exchange.md`](design-exchange.md) is its design. A native program
reads the texts of a stranger with `Dag::from_texts`, joins them with
`Dag::grow`, which takes the largest closed set and keeps the objects that
wait, and answers with `exchange::Peer`.

Two things of the first plan are not built:

- **One function for `Dag::grow` and `EventStore::admit`.** `admit` writes
  files under a lock and takes a set whose parents are held. No program needed
  the store on disk to keep objects that wait.
- **The exchange in the page's module.** A page has `since`, and section 5 shows
  the exchange over it. A `Peer` for a page needs the same functions as exports.

`Since::Tips` stays as it is, for a replica that reads its own keeper and so
takes husks (law 74).

### What we do not build

- **A policy for two owners**, or an object that names owners (section 2).
- **A session, a position or a list of peers in the library.** What the other
  side said is one value, a `Peer`, that the program keeps. If the program
  loses it, it starts from an empty one and sends everything once.

An earlier version of this section also left out a type for the message,
because the library would never look at its lists. An application then wrote
the exchange by hand and showed that the library must look at them: whether a
side owes an answer follows from the report, and a report needs its writer's
signature where a third program can write to the transport.

### What stays outside the library

The relay, the envelope and its secret, the invite and its picture, where a
program keeps its secret key, the choice of the transport, the limit on bytes,
and how often a program answers. Each is a decision of the application. This
library gives it a value to carry and a function that reads what arrived.

## How the published work shaped this design

- **Martin Kleppmann,**
  [*Making CRDTs Byzantine Fault Tolerant*](https://martin.kleppmann.com/papers/bft-crdt-papoc22.pdf).
  Two replicas with the same heads hold the same updates, because heads are
  hashes. A replica decides whether an update is valid only from what the
  update rests on. This is why `hold` can be a list of tips, and why `Proven`
  is a reading of the set.
- **Secure Scuttlebutt,**
  [the protocol guide](https://ssbc.github.io/scuttlebutt-protocol-guide/).
  An identity is one key, and a lost key is a new identity. We keep the root
  key apart from the device keys, so that a lost device is not a lost person.
- **Matrix and Keyhive,** as section 2 describes. Authority that lives inside a
  merged history needs a rule for concurrent removals. We keep it outside.
  In Keyhive, a revocation adds a signed statement and deletes nothing.
  `KeyRevoked` works in the same way.
- **Mark Miller.** A program holds the other person's root as a value that it
  received at the meeting. It does not search the store for it.
- **Edward Kmett.** The exchange is a join, and `lack` is antitone in what the
  other side holds. The two facts make loss, repeats and old reports safe.
- **Conal Elliott.** The meaning came first: a store of two is one set of
  objects and one reading for each person. The policy and the message were then
  already there.
- **Alexis King.** A text from outside is not an object until its name was
  computed and its parents are held. Stage 1 puts this in the argument of the
  constructor.
