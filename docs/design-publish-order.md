# Design: a name appears after its content

This note was written before the change was made. For what was
implemented, see `SPEC.md` (law 135) and `CHANGELOG.md`. Line numbers
refer to `store/src/store.rs` and its modules at commit `1f62218`, before
the change.

## The problem

Issue 83 describes a fault that an application hit: a second reader on one
device saw the names of ten objects before it could read their content,
and it asked the network for objects that the device was about to hold.
The general rule is this: a writer makes the content whole and durable
first, and only then makes the name visible to another reader.

The store of files learns every name from a directory listing or from a
record file. This note lists each place where a reader can learn a name,
says in what order the store writes it, and says whether a reader on the
same disk can see the name before the content is whole and durable.
"Durable" means that the bytes were synced before the file got its name.

## 1. Where a reader learns a name

| Where a reader learns a name | Written at | Order today | Can a reader see the name first? |
|---|---|---|---|
| An entry of `objects/` | `EventStore::place`, line 766 | Stage each print in a temp file, sync all bytes, rename each temp, sync the directory. | No. The name is the result of a rename. The rename follows the sync of the bytes. |
| A husk that replaces an object | `Decision::husk` in `decision.rs`, line 325, with `replace`, line 1203 | Stage the husk in a temp file, sync it, rename it over the object, sync the directory after the last file. | No. A reader finds the whole object or the whole husk. |
| An entry of `groups/` (the record of a group) | `EventStore::put_group`, line 805, with `put_durably`, line 1185 | Stage, sync, rename, sync the directory. The record is written before the first member. | No for the record file. Yes for the names inside it: see section 2. |
| The tips in `.heads` | `record::write`, `record.rs` line 147 | The hold removes the record before its first placement, places every object, and writes the record last. The write creates the file at its final name and then writes its bytes, with no sync. | Not the tips: each tip was renamed and synced before the record is written. A reader can see the file itself while it is cut short, and it then reads no record (laws 61 and 65). |
| The mark in `.writes` | `writes::write`, `writes.rs` line 119 | The same as `.heads`. | The mark names no object. A mark that is cut short does not parse, and the reader lists. |
| An entry of `quarantine/` | `EventStore::quarantine`, line 879, with `rename_into`, line 1336 | Rename an existing, durable file out of `objects/`, and sync both directories. | No. The file was complete before the rename. |
| `.gitattributes` and `.gitignore` | `EventStore::gitattributes`, line 816, and `record::write` | `put_durably`. | No. These files name no object. |
| A temp file in `objects/`, `groups/` or the root | `Written::into`, line 1309 | Created under a random name that is not an object's name. | A reader learns the temp as a stray: `verify` reports it, and no read takes it for an object. |
| The frontiers, the indexes of what rests on what, and the memory of a handle | Memory only | Not stored. | They are built from the listings above, so they are as complete as the listings. |

Three places wrote the order of the first four rows by hand: `place`
(a batch), `put_durably` (one file) and `replace` (one file, no sync of
the directory). The three copies agree today, but a fourth writer of a
name would have to copy the order again, and nothing tests it.

## 2. The record of a group is the one name that comes first

A group record names the members of a group. Pull request 184 writes the
record before the first member, because a reader that lists `objects/`
and then `groups/` must find the record of every member that it finds.
So the record is the one place where a name is visible before its content.

This does not break the rule, for two reasons:

- The record is a declaration, and a reader never takes it for a held
  object. A reading holds back each member until it holds every member
  (law 134). The tips, the history and the record of heads never name a
  member before all members are placed.
- The record itself is whole and durable before any member is renamed.
  Its content is the names, and the names are complete.

This note keeps that order. If the members were written first, a reader
could find part of a group with no record.

## 3. The change

The change makes no new order. It makes the existing order one function
and tests it.

1. `publish` in the new file `store/src/store/publish.rs` runs the order:
   stage every file in a temp file, sync the bytes, rename each temp to
   its name, sync the directory. `EventStore::place`, `put_durably` (the
   group record, `.gitattributes`, `.gitignore`) and `Decision::husk` call
   it. `replace` is removed. A caller sees no change in its interface.
   The pieces that `publish` uses (`Staged`, `Written`, `stage`,
   `rename_into`) move into the same file.
2. The record of heads and the mark of the last hold stay as they are.
   Each is its own content and names no file that waits for it. The order
   of the record of heads (after the last sync of a directory) is the
   state machine of `record.rs`, and the law checks it.
3. The unit tests get one hook. `fault::look` runs a function before each
   step of each write, so that a test reads the files at the step. The
   existing `fault::inject` still fails a step.

## 4. The law

Law 135 states the rule and a property test checks it. The test draws a
script of writes: an append, a run of appends, an adoption of objects from
another store, and a group of two to four objects. A fault cuts some
writes at a step. Before each step of each write, and after the write, the
test reads the files with a fresh handle and with a handle that read the
store before. It checks that:

- no file of `objects/` reads as unread;
- each tip of the record of heads loads;
- each record of a group reads;
- no member of a group is in the history while a member is missing;
- the steps of each write follow the order stage, sync, rename, sync of
  the directory, and the record of heads is written after a sync of the
  directory.

A mutation shows that the law can fail. One mutation writes each file at
its final name before its bytes are whole. A second mutation renames each
temp before the sync. The law fails for each. The pull request reports
both.

The law is over sequences, so it runs once at 20,000 cases before the
change is ready. The count in the tree stays at the count that the suite
can afford.

## 5. What the note does not change

- No stored byte, no constructor and no vector changes.
- A power loss can still lose the record of heads or cut it. The reader
  derives the heads from `objects/` then.
- A program that writes into `objects/` by another door (a checkout, a copy
  of files) can show a name before its content. The store cannot order such
  a write. `verify`, `fsck` and law 62 name and repair its effects.
