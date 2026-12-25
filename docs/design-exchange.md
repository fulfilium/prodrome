# Design: the exchange of two holders of one store

This note is stage 3 of [`design-two-owners.md`](design-two-owners.md). It
describes the part of the `dag` crate with which two programs that hold one
store tell each other what they lack. For what is implemented, see `SPEC.md`
section 3, "An exchange", and the laws of section 9 that it names.

Three terms from the SPEC are used throughout. A *store* is a set of objects,
closed under parents: when it holds an object, it holds what the object rests
on. A *tip* is an object that no other object of the set rests on. A *husk* is
an object whose keeper erased its sealed content. A *sendable* object is whole
and rests only on whole objects.

## What it means

Take two holders, `mine` and `theirs`. The aim of an exchange is that each one
holds the union of the two sets. So the exchange of objects is a join of sets,
and `Dag::grow` is that join. It needs nothing that is about an exchange: any
text may come from anywhere, in any order, many times.

What is left is knowledge. To send only what the other lacks, a holder must
know what the other holds. It knows this only from what the other said. So the
library needs one value for each other holder:

- what the other said that it holds in the present exchange, and what we
  answered to that;
- everything that the other ever said it holds.

That value does not contain the objects that we hold. They are an argument.
One set of objects can then serve many others, as a server does, and the two
values can change in any order.

A list of names denotes the set of the objects that the names are or rest on.
We write `↓names` for it. A name that the reader does not hold adds nothing to
what the reader can use.

### A report

A *report* is what a holder says about sets. It has two lists of names, and one
word that states what caused the letter:

| Field | What it denotes |
|---|---|
| `both` | The objects that the writer knows both hold: `mine ∩ ↓(what the reader reported in this exchange)`. |
| `more` | Other names whose objects the writer holds: the tips of its set, and the tips of the objects in this letter. |

The writer holds `↓(both ∪ more)`. We call it what the report *holds*.

| Word | What caused the letter |
|---|---|
| `Begin` | The writer itself: its transport connected, it wrote, or its clock ran. |
| `Answer` | A letter of the reader that arrived. |

Why the two lists are not enough: let ada send the letter `L`, and then hear a
report `R` of bo. Two histories lead to this.

1. `L` was lost. Bo connects again, and sends `R`. Ada owes `L` again.
2. `L` arrived. Bo refused its objects, and answered with `R`. If ada sends `L`
   again, bo answers with `R` again, and the two never end.

If the letter holds the two lists alone, ada has the same state and reads the
same bytes in both histories. No rule of ada can then be right in both. So the
letter itself must differ.

We looked for a difference in what a letter already holds. The candidate was
"a letter that begins has an empty `both`". It fails, because an answer has an
empty `both` also: when the two know nothing in common, as when each refuses the
objects of the other. So the name of the constructor states the cause. It adds
no field and no byte, and the signature of a report covers it.

Why the tips of the set are not enough: let both hold `c`, let ada add objects
over `c`, and let bo add others. Each tip is a name that the other does not
hold. Neither can read the report of the other, so each one sends its whole set
again. When a letter has a limit, each one sends the first few objects of `c`
again, and they do this for ever. The same occurs when a tip rests on a husk
that the other never received. With `both` and the tips of what the letter
itself carries, each letter names something that its reader can find. The part
that the two know they share then grows with each letter.

### What is owed

`Peer::owes` is a function of what I hold and of what the other said. It has no
clock, counter or list of sent letters.

- If I have heard nothing, I owe a letter. It says what I hold.
- If the other's report names objects and has an empty `both`, its writer knows
  of nothing that we both have. I owe a letter.
- If the other's `both` covers what I can send and what I know both hold, and I
  hold each object that it names, then the other knows all that I could tell
  it. I owe nothing.
- Otherwise I owe a letter: my report, and the objects that I can send and that
  the other's report does not cover, in causal order, up to the limit.

The second rule is needed because a program that starts again leaves out the
objects that an earlier run saw reported. If I lost my store in the meantime, I
must say so, or neither of us sends anything. The third rule asks whether I
hold what `both` names for the same reason.

`both` answers "did my objects arrive?". The writer does not need to remember
what it sent, because the other says it.

A letter that is lost leaves the same letter owed. The holder that writes the
last letter can still owe it until it hears again, because over a transport that
loses letters no holder can know that its last letter arrived. If that holder
begins once more, the answer shows it what arrived, and it stops owing.

### When a program sends

The library says what a letter holds, and the program says when it begins:

- When its transport connects, and after it wrote, it sends `begin`, owed or
  not.
- When its clock runs, it sends `begin` if `owes` is true.
- After it hears a letter, it sends what `answer` gives, or nothing.

`answer` always gives one answer to a letter that begins, also where the program
owes nothing. Without that answer the other program could owe for ever: let ada
begin with an object that bo lacks, let bo answer, and let ada have nothing more
to tell. Bo cannot know that its answer arrived. When bo's clock runs, bo
begins, and the answer of ada tells bo what ada has. Two empty stores also send
two letters, and not one.

After a letter that answers, `answer` gives nothing where the program owes
nothing, and nothing where the answer has the same report as its last answer in
this exchange. This makes the answers end where a reader refuses objects. Let
each of two programs refuse an object of the other. Each then owes the other the
same letter for ever, and each letter that arrives would cause the next. An
equal answer to an answer tells the other nothing new.

A letter that begins opens a new exchange. The `Peer` forgets its last answer
when it hears one, so the reader answers what it owes, whatever it sent before.
A letter that was lost thus goes again as soon as *either* side begins.

After a program began, it waits for the first answer. `answer` gives nothing
until then, because the letter that began holds all that an answer would.

The five questions decide where the rule against equal answers lives. (1) The
last answer is a part of what this holder knows about the exchange: what the
other was told since it began. (2) The `Peer` makes the answer, so it has it. (3)
Law 280 bounds the answers, and it holds for no program that breaks the rule.
(4) In the `Peer`, no program can break it. (5) It removes one field and one
comparison from each program, with the paragraph that explained them.

### Which laws come free

The set of objects is a join-semilattice: its join is commutative, associative
and idempotent. The set of the names ever said is another. So loss, repeats and
order change neither, once each letter arrived.

What the other lacks is a residual: `sendable(mine) \ ↓said`. It is antitone in
what the other said. A report that says less than the other holds makes me send
too much, and never too little.

What the other reported in the present exchange is the one value that is not a
join. It must be able to shrink: when the other loses its store, its next report
says less, and it gets the objects again. So a report that begins replaces what
was heard before, and so does the first answer after I began.

The answers after that are a join. In one exchange the writer keeps its store,
and an older answer can arrive after a newer one. We first let each report
replace the one before it. The runs of law 280 then found two holders with
several letters on their way, each refusing objects, that answered each other
for ever: each late report took away what a newer one had said. When the names
of the answers add up, each new answer states more than the last, and a history
has a limited number of names. This gives the bounds of law 280.

### Why the answers end

Let a history have `n` objects. With a fixed limit, the report of an answer is a
function of two sets: what I hold, and the part of it that I know the other to
hold. After the last letter that begins has arrived, both sets only grow, because
answers add up. An answer that has the report of the last one does not go, so
each answer after the first one needs that one of the two sets grew.

- Each of my two sets grows at most `n` times, so I send at most `2n + 1`
  answers, and the two holders send at most `4n + 2`.
- After the last new object has arrived, what each one holds is fixed. Only the
  known part grows, so each sends at most `n + 1` answers, and the two send at
  most `2n + 2`.
- Where one side begins and nothing else is on its way, an object can arrive at
  one side only, because the other side sent it. So the two sets that the sides
  hold grow at most `n` times together, and the two known parts at most `2n`
  times. The letter that begins and the first answer of each side add three:
  `3n + 3` letters.

One list needs care: the `both` of a letter that begins. Its writer took it from
an earlier exchange, and I can have lost my store since then. The first answer
is newer than my loss, so its `both` replaces that of the letter that began,
while all other names add up. The runs of law 269 found this case at 20,000
cases: with the old `both` kept, I owed nothing as soon as the lost object
arrived again, and the other never got my newest object.

After a loss, both can still be silent until one of them begins: see "An old
letter that hides a loss".

## The types

```rust
/// What one holder says about what it holds, and what caused the letter.
pub enum Report {
    Begin { both: BTreeSet<Hash>, more: BTreeSet<Hash> },
    Answer { both: BTreeSet<Hash>, more: BTreeSet<Hash> },
}

/// A report, and the objects that its reader lacks, each as its text.
pub struct Letter<R = Report> { pub report: R, pub prints: Vec<String> }

/// What one other holder said, and what we answered.
pub struct Peer { last: Last, reached: BTreeSet<Hash> }
enum Last { Unheard, Heard { report: Report, then: Then } }
enum Then { Nothing, Asked, Began, Answered(Report) }

impl Peer {
    pub fn new(reached: impl IntoIterator<Item = Hash>) -> Peer;
    pub fn owes(&self, mine: &Dag<E>) -> Result<bool, _>;
    pub fn begin(&mut self, mine: &Dag<E>, print_of, limit: usize) -> Result<Letter, _>;
    pub fn answer(&mut self, mine: &Dag<E>, print_of, limit: usize) -> Result<Option<Letter>, _>;
    pub fn hear(&mut self, report: Report);
    pub fn names(&self) -> &BTreeSet<Hash>;   // every name given or heard
    pub fn reached(&self, mine: &Dag<E>) -> Result<Reach, _>;
}
impl Extend<Hash> for Peer { … }   // names that another run of the program heard
```

`begin` gives the letter that a program sends for a reason of its own. A program
that wrote a new object can keep only the new print in that letter: the report
stays true. `answer` gives the letter that a program sends because one arrived.

Both take a function that gives the text of an object. A program must not
print an object again that it read (law 209), because the reader of a schema
may keep less than the text holds. `Dag::print` is that function where the
reader keeps everything, and a store's `kept` is one for every schema.

The limit counts the bytes of the texts. A letter that has something to send
carries at least one object, so an object larger than the limit still arrives.
The limit does not count the report. A transport with a largest message needs
room for both.

`new` takes the names that the other said before the program started. A program
that keeps them shows "arrived" at once, and its first letter leaves out what
they cover. They are a guess about today, and the first report replaces it.

A letter of an earlier build has the word `Report` and does not state what caused
it. `Letter::parse` refuses it and names the word.

## Who may say what another holds

Only that holder. In the first instance below, a third program can also write
to the transport. The texts of objects need no trust: each has the name of its
content, and its author signs it. A false *report* does harm: a holder that
believes it does not send what the other lacks, and shows "arrived" for an
object that did not arrive.

So a report can be signed. `Letter::sign` signs the report of a whole letter.
The `SignedReport` states the key of its writer, keeps its report private, and
gives it only through `open(reader)`, which answers the key that signed and the
report. The program has one `Peer` for each key that it knows, and gives the
report to that one. A program that receives a letter with a false signature
gives the texts to its set and gives nothing to a `Peer`.

The signature covers the key of the reader, because `both` is a statement about
one reader. Let three programs read one line. If bo hears ada's answer to a
third program, its `both` is not about bo, and bo sends ada objects and answers
that ada did not ask for, or holds back what ada lacks. With the binding, bo
ignores that report, and the objects of the letter still join.

A program can answer a writer that it does not know. It hears the report with a
new `Peer`, sends one `answer`, and drops the `Peer`. It believes nothing about
the other person from it.

A program can also send before it knows any reader, as one that invites a person
does: it signs the report for its own key, so that the report opens for no other
program, and whoever receives the letter takes its prints alone.

The signature is over the word `prodrome report `, the key of the reader and the
text of the report. The signature of an object is over `prodrome object ` and
its name. No text begins with both words, so no signature serves as the other. The
same function signs bytes of the application, under the word `prodrome bytes `.

A signed report has no protection against a repeat: a third program can send an
old one again. This is the case of an old report above, and it heals.

## Three users of one type

| | Two people | A page and its server | Two clones |
|---|---|---|---|
| What one side holds | The set on a device | The page: its copy. The server: the store of record | A store |
| Its `Peer`s | One: the other person | The page has one. The server has one for each page | One for each other clone |
| Transport | Loses, repeats, reorders, and a third can write | Loses. The connection says who writes | A file system or git |
| Report | Signed | Not signed | Not signed |
| Limit | The size of one message, less the report | The size of one request, less the report | None |
| "Settled" | The object is in `reached` | The object is in `reached` | The two sets are equal |

**Two people.** The type was derived from an application of this kind, which
wrote the exchange by hand. It fits. The rule for what is owed corrects a fault
that the hand-written one has: when an answer is lost and the other sends its
objects again, that program does not answer, because no object was new to it.

**A page and its server.** Settled means "under the server's heads". The heads
are a report by the server, so the settled objects are `reached`, and what the
page has not sent is what the server lacks. One fact is missing: a server can
*refuse* an object, by its own rule, and the page shows the reason. A refusal is
no statement about what a holder has. It stays where it is, in `Dag::refuse`,
and the transport carries it. A page takes a refused object out of what it
offers. Otherwise each letter carries it, and refused objects that fill the
limit stop the objects after them.

**Two clones.** `prodrome sync` and `prodrome adopt` read both stores directly,
or git moves the files. This is the exchange with no limit and with a
transport that never fails: each side reads the other's set itself, so no report
is needed. A `Peer` between the two gives the same union, and a test checks it.
We do not change these verbs, because a letter adds nothing to a direct read.

## A text from a stranger is parsed once

`dag::read_text(schema, text)` gives the name of a text and either the object or
the reason that it is none. It computes the name, so no caller hashes a text and
no text comes with a claimed name. It refuses a text that is not the one
canonical form of its object. Such a text would give one object two names, and
its writer's signature covers only one of them.

`Dag::from_texts` builds a set from texts through the same function, and the
page's stranger constructors use it. So a page and a Rust program agree on
which texts are objects.

A keeper's own files are not a stranger's texts. A store can hold an old file in
a form that is not canonical. `verify` reports it, and the store still reads.

## A proof that grows

`Proof` states which objects a registered key signed. A program that adds one
message made the proof of all messages again.

A proof is a fold over the set, and the facts that it needs only grow: which
signatures verify, which key objects count, and which objects each revocation
rests on. What an object rests on never changes. So the proof of the union
follows from the proof of a part and the objects that joined:

`proof(S).grow(S ∪ T, T) = proof(S ∪ T)`

The objects to decide again are few: each new object, the object of each new
signature, and, when a key object starts to count, each object that the key
signed. The proof keeps these facts, and so it can grow in any order. `Proof::of` is the empty proof grown by the whole set, so there is one
function that decides, and the proof holds no cache. Whether a signature
verifies is a function of the `Signed` object, so `grow` takes a table of
checks (`sign::Checks`, law 49) that remembers the results of that function.
Proofs under different registrars can share the table, and then check a
signature once while the table holds it. There is one `grow` and no second
method without a table: a program that wants no table passes
`&Checks::new(0)`, and pays only for a hash of each new signature. The names
in `T` come from
`Dag::grow`, which answers the objects that joined. A set that loses objects, or
in which an object becomes a husk, needs a new proof.

## Five questions for each concept

**`Peer`.** (1) What one other holder said. (2) The set does not hold it: it is
about another set. (3) `hear` is a join on `reached`. On what the other reported
it is a replacement where an exchange begins, and a join after that. (4) A
program cannot repeat an answer or keep a wrong "sent" list, because the `Peer`
holds the last answer. (5) The hand-written exchange of an application, and its
rule for when to answer.

**`Begin` and `Answer`.** (1) What caused a letter: its writer, or a letter of
the reader. (2) No other part of a letter holds this fact: see "A report". (3)
One that begins gets what is owed (law 279), and the answers end (law 280). (4)
Of the library, only `begin` and `answer` make a letter with prints, and each
writes its own word. (5) The comparison with the last text that each program
sent, and the wait for the next connection of the writer.

**`Report`, with `both`.** (1) Two sets that its writer states. (2) `both`
follows from my set and the last report. It must be in the report because the
reader has neither. (3) `both ⊆ holds`, so the type stores the difference. (4)
Two lists that overlap denote the same as two that do not, so no list from
outside is invalid. (5) The answer to each letter that had something new, and
the names of all unsendable objects in each letter.

**`SignedReport`.** (1) A statement with its author. (2) An object's signature
does not serve: a report is no object, and it must not be stored. (3) A
signature for one word, reader or report verifies for no other. (4) The report
is private until `open` checked it. (5) The second signature form that an
application made for itself.

**`read_text`.** (1) A partial function from a text to an object, with a total
name. (2) The name is in the text. (3) It answers an object exactly when the
text is the object's print. (4) No row has a claimed name. (5) The hash that
each caller computed.

**`Proof::grow`.** (1) The proof of the union. (2) `Dag::grow` already answers
what joined. (3) The equation above, in every order. (4) `taken` is the answer
of `grow`, and no caller keeps a list. (5) The proof made again for each letter.

## How each of these people would look at it

- **Conal Elliott** asks what a letter means apart from when it is sent. It
  means its report and its objects, and each is a set.
- **Edward Kmett** asks which laws are free: those of the two joins, and the
  antitone residual. The answers of one exchange are a join also. Only the start
  of an exchange needs its own law.
- **Alexis King** asks where a text becomes an object: in `read_text`, once. A
  report that nobody checked has another type than one that was checked.
- **Mark Miller** asks who may say what the other holds: the other, to this
  reader. The program holds the other's key as a value.
- **Leslie Lamport** asks what is true after any order of events. What I hold
  and what was reached are the unions of what arrived. Two histories that need
  different answers must differ in the state or in the bytes, so a letter
  states whether it begins. When letters arrive again and either side begins,
  both hold the same sendable part, and the exchange ends.
- **Martin Kleppmann** asks what two devices see after a time apart. Each sends
  what the other lacks from the last report that it heard, and one answer
  corrects a report that is too old. The one that comes back gets what was lost
  while it was away, also when the other never lost its connection.
- **The Pijul and git maintainers** ask that no stored byte changes. None does.
  Git's protocol also sends "have" lines that the other side answers with those
  it shares. `both` is that answer.
- **Justin Le** asks that the parts compose. `Peer` does not know signatures,
  and `SignedReport` does not know objects.
- **The Rust maintainers** ask for the smallest interface. `owes` and `names`
  borrow. `begin` and `answer` change the `Peer`, so they take it by `&mut`.

## The laws

SPEC section 9 states them, with the test of each:

- **269.** After any loss, repeat and order, and whatever each holder refuses,
  the answers end once letters arrive again and either side begins, or both at
  one moment. Each then holds all that it takes of the sendable part of the
  other. This holds for any limit where nobody refuses, and otherwise for a
  limit with room for the refused objects and what rests on them.
- **270.** Two that hold the same whole set end after two letters.
- **271.** What is reached only grows. It does not depend on whether a report or
  the objects that it names came first. To hear a letter twice, with no answer
  between, is to hear it once.
- **272.** What the other reported can shrink. When the other lost its store, it
  gets again what it lacks, once either side begins.
- **273.** A signed report opens for its reader alone and names its writer. So a
  report by a third writer changes nothing that is known of the other.
- **274.** A stranger's text is an object only in its canonical form, and the
  page and Rust agree.
- **275.** A signature under one word verifies under no other.
- **276.** The proof of a set grown is the proof of the whole set.
- **279.** One that begins gets what is owed. A letter that was lost goes again
  when the other side begins, and its writer need not begin.
- **280.** The answers end. In a history of `n` objects the two send at most
  `4n + 2` answers after the last letter that begins has arrived, and at most
  `2n + 2` after the last new object has arrived also. Where one side begins and
  nothing else is on its way, at most `3n + 3` letters go.
- **281.** The word of a letter costs no byte, and a letter with the word
  `Report` is refused.

### An old letter that hides a loss

The runs of law 269 found this case. Ada holds an object, and bo has said that
bo holds it. Bo loses the store. Then an old letter arrives, which ada wrote
when ada held nothing. Bo now holds nothing, and hears that ada holds nothing,
so bo owes nothing. The old letter begins, so bo answers it with a report that
has no name. For ada this is one more answer of the exchange before the loss, and
it adds no name. So ada owes nothing. Both are silent.

An answer that bo wrote before the loss can do the same. If it arrives at ada
after the loss, ada adds its names to what bo reported, and does not send the
objects that they name.

No function of the set and the letters can tell this from two empty holders
that are done, because bo has the same set and has heard the same letter in
both cases. A name for each run of a program would tell them apart, but each
report would then need two more fields, and each program a source of names.
A letter that begins ends the silence instead. A program that lost its store has
started again, so its transport connects, and it begins. If the old letter
arrives after that, the next letter of either program that begins ends the
silence.

For the same reason a program keeps one `Peer` for each store of the other
holder. Two programs of one holder with two stores are two peers.

## What it does not do

- It does not tell the other that an object was refused. The writer offers the
  object again in each letter, with all that rests on it. The answers end,
  because `answer` does not repeat one (law 280). But where these prints fill the
  limit, the objects after them do not go. The runs of law 269 found this at
  once with a limit of one print and a reader that refuses one object. A program
  whose reader refuses objects tells its writer so by its own means, and the
  writer removes them from what it offers. Two programs with different schemas
  can be in this state.
- It does not limit the names in a report. A report has one name for each tip.
  Take a history in which each change is signed. If each next change rests only
  on the change before it, each signature stays a tip. We measured a letter
  with no print: 68,048 bytes at 1,000 signed changes and 680,048 at 10,000. If
  each next change names the signature, the letter has 117 bytes at both. But a
  signature is not a write: such a change does not replace the signed write, and
  `verify` reports the dep as `foreign`. A store's `append` rests a change on the
  heads of its entity (`registers::deps_for`). So a long report lasts until a
  snapshot (stage 2 of the other note) rests on the tips, and the other holder
  has received it and reported again.
- It keeps no index, so each letter walks the whole set, and its time
  grows with the set. On a small ARM machine with two cores, in a release build,
  an `answer` that owes nothing takes 2.5 ms at 2,001 generated objects and 41 ms
  at 20,001. With one new object it takes 4 ms and 65 ms. This serves two people,
  and a server that makes one answer for each page.
- It does not resend by itself, and it does not know whether the other is there.

## What replacing a hand-written exchange showed

An application had written its exchange by hand, in Rust. We replaced it with
this one in a copy of that program, and its 40 tests pass unchanged.

| Lines of code, without comments and blank lines | Before | After |
|---|---|---|
| The file that holds the conversation | 331 | 314 |
| Of these, the nine functions that exchange | 97 | 77 |
| The file that holds the form of a letter | 97 | 37 |

The two files together are 77 lines shorter, of 428. What went is the part with
rules that are easy to get wrong: the function that computed what the other
lacks, the check of each text and its name, the signature of a report and its
form as text, and the cost of a new proof for each letter. The rest of the first
file is about a conversation, and an exchange does not make it shorter. The
function that hears letters grew from 28 lines to 32: it answers each writer
from what that writer said, where it had one answer for all.

The replacement also changed this design. The letter that goes also where none
is owed, the signature on a whole letter, and the key inside the signed report came from
the lines that the program still had to write without them.
