//! The verbs, as clap declares them.
//!
//! Nothing here decides anything: the types are the parse boundary and the
//! whole of the command line's grammar, and [`crate::run`] is what reads them.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

/// What the command line says of the schema that it opens a store at.
pub const COMPOSED: &str = "\
This command opens every store at the todo schema composed with the schema
of definitions. `define` writes a Defined event. A program that opens a
store at the todo schema alone, such as prodrome 0.11.0, reads the store as
before until some program writes the first Defined event to it. From then,
that program reads the Defined event as a file that does not parse, and it
refuses every write to the store. So `define` writes the first Defined event
of a store only with --start-definitions.";

/// `prodrome` — a store of todos, priced as functions of time.
#[derive(Debug, Parser)]
#[command(name = "prodrome", version, about, long_about = None, after_help = COMPOSED)]
pub struct Cli {
    /// The store to read or write. Defaults to `./roadmap` when that directory
    /// exists, and to the current directory otherwise.
    #[arg(long, global = true, value_name = "DIR")]
    pub store: Option<PathBuf>,

    /// Actors whose lifecycle and repricing events only CLAIM (§5). This is
    /// the READER's policy, not the store's: a store holds no policy, so
    /// naming a roster here is how one reader asks for the confirmed reading
    /// and the claimed one side by side.
    #[arg(
        long,
        global = true,
        value_name = "NAME,…",
        value_delimiter = ',',
        env = "PRODROME_UNTRUSTED"
    )]
    pub untrusted: Vec<String>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Create a store: `<dir>/objects/`, holding the prodrome's genesis. The
    /// objects are the whole store; its tips are derived from them.
    ///
    /// Exit status:
    ///   0  the store is created
    ///   2  the command refused: a bad argument, or a directory that is
    ///      already a store
    #[command(verbatim_doc_comment)]
    Init {
        #[arg(value_name = "DIR")]
        dir: PathBuf,
    },

    /// Append a todo: a `Created`, the `SpecRevised` that prices it, and a
    /// content record when there is a `--detail` to record.
    ///
    /// Give the price in one of seven forms: a number (`--priority`), a
    /// decay onto a day (`--deadline`), the price of another todo, of this
    /// store or of another store (`--as`), a call of a word that `define`
    /// gave the store (`--call`), the price of another todo as it stands
    /// now (`--snapshot-of`), a term (`--term`), or a group of todos
    /// (`--all-of`). With `--as`, the todo
    /// reads the other todo's price at every instant, and nobody writes to
    /// it when that price changes. A todo of another store is read only
    /// where `list` and `show` are given that store with `--with`. With
    /// `--snapshot-of`, the todo reads the other todo's price as the command
    /// reads it now, and no later write changes it.
    ///
    /// Exit status:
    ///   0  the name of each object written is on the standard output
    ///   2  the command refused: a bad argument, a todo that the store
    ///      already holds, a price that `--as`, `--call`, `--snapshot-of`
    ///      or `--term` refuses, or a store that cannot be read or written
    #[command(verbatim_doc_comment)]
    Add {
        #[arg(value_name = "ID")]
        id: String,
        /// What the todo asks for. Stored as the `Created` event's text and as
        /// the record's body.
        #[arg(long, value_name = "TEXT")]
        body: String,
        /// Longer content, stored on a record. Without it no record is
        /// written: an empty record is not content.
        #[arg(long, default_value = "", value_name = "TEXT")]
        detail: String,
        #[command(flatten)]
        price: Price,
        #[command(flatten)]
        with: With,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Change the text of a todo: append a content record with its new body,
    /// its detail and a note.
    ///
    /// `restate` also settles a content conflict. A todo that two copies of a
    /// store added under one id, with different bodies, reads with
    /// `conflict:content` after the copies are joined. Where only one of the
    /// two copies gave a `--detail`, its record replaces the other body, and
    /// no conflict is reported. The record of `restate` has seen every content
    /// record that the store holds for the todo, so `show` prints its body and
    /// no `conflict:content`. A reader that has seen only one of the two
    /// bodies should first read both with `show`. Two copies that each ran
    /// `restate` on one todo also read a conflict after they are joined.
    ///
    /// The record replaces the whole content of the todo: a detail that is
    /// not given is empty after `restate`. `restate` writes no price and does
    /// not change the text of the `Created` event.
    ///
    /// Exit status:
    ///   0  the name of the object written is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Restate {
        #[arg(value_name = "ID")]
        id: String,
        /// What the todo asks for now. Stored as the record's body.
        #[arg(long, value_name = "TEXT")]
        body: String,
        /// Longer content, stored on the record.
        #[arg(long, default_value = "", value_name = "TEXT")]
        detail: String,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append a `Completed`.
    ///
    /// Exit status:
    ///   0  the name of each object written is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Done {
        #[arg(value_name = "ID")]
        id: String,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append a `Cancelled`.
    ///
    /// Exit status:
    ///   0  the name of each object written is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Cancel {
        #[arg(value_name = "ID")]
        id: String,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append a `Reopened`.
    ///
    /// Exit status:
    ///   0  the name of each object written is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Reopen {
        #[arg(value_name = "ID")]
        id: String,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append a `SpecRevised`: a new price, in force from its instant on.
    ///
    /// With `--as`, the todo reads the other todo's price from the revise's
    /// instant on, and its earlier price before it. The other todo can be a
    /// todo of another store (`--as DIR/TODO` or `--as GENESIS/TODO`). A later revise with
    /// `--priority` or `--deadline` ends the reference from its own instant
    /// on. A revise of the other todo changes the price of this todo, and
    /// writes nothing to it.
    ///
    /// A revise that removes a reference of a loop from the current price of
    /// its todo ends the loop.
    ///
    /// With `--call`, the todo reads the body that the word names now. The
    /// call holds the body's hash, so a later `define` of the word changes
    /// nothing that this revise wrote. To follow the new body, revise the
    /// todo with `--call` again.
    ///
    /// With `--snapshot-of`, the todo reads, from the revise's instant on,
    /// the other todo's price as the command reads it at that instant, for
    /// every instant. A later write to the other todo changes nothing that
    /// this revise wrote. To take the price again, revise with
    /// `--snapshot-of` again; to follow it, revise with `--as`.
    ///
    /// With `--without`, the todo is the group that it is now, without the
    /// members that the option names. It is one form of the price, so it
    /// cannot be given with another form in one revise.
    ///
    /// Exit status:
    ///   0  the name of each object written is on the standard output
    ///   2  the command refused: a bad argument, a price that `--as`,
    ///      `--call`, `--snapshot-of` or `--term` refuses, or a store that
    ///      cannot be read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Revise {
        #[arg(value_name = "ID")]
        id: String,
        #[command(flatten)]
        price: Price,
        #[command(flatten)]
        removal: Removal,
        #[command(flatten)]
        with: With,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append a `Defined`: give the word NAME the body BODY, and print the
    /// body's hash.
    ///
    /// BODY is a term of FPL in the grammar of SPEC §2, in which a field can
    /// hold a parameter, `Arg(index=N, sort='S')`. The sort S is one of
    /// `term`, `unit`, `real`, `instant`, `span` and `entity`. The indices
    /// are 0, 1, 2 and so on, each with one sort. A call of another body is
    /// `Call(definition='WORD', args=(…))`: WORD is the hash of the body, or a
    /// word of this store, which the command writes as the hash that the word
    /// names now. For example:
    ///
    ///   prodrome define not "Gate(gate=Arg(index=0, sort='term'),
    ///     body=Offset(delta=-1.0, term=Arg(index=0, sort='term')))"
    ///
    /// A call in the body whose arguments hold no parameter must fit its
    /// callee now, or the command refuses it, because it never fits. A call
    /// whose arguments hold a parameter is checked at each call of the body.
    /// The standard error names the hash that each word of the body named
    /// (`not = 1767cb11…`).
    ///
    /// NAME is a letter, then letters, digits and `_`, and it is not 64
    /// lowercase hex characters, which read as a hash.
    ///
    /// A todo calls the word with `add` or `revise` and `--call NAME --arg V`.
    /// A call holds the hash of the body and never the word, so a later
    /// `define` of the word changes no call that exists, and the command says
    /// so on the standard error.
    ///
    /// The first `Defined` of a store is a step that cannot be undone. A
    /// program that opens the store at the todo schema alone, such as
    /// prodrome 0.11.0, then reads the store without the `Defined` and the
    /// writes that rest on it, and it refuses every write to the store. So
    /// the command writes the first `Defined` of a store only with
    /// `--start-definitions`.
    ///
    /// The store itself refuses no `Defined` and no call: a program can
    /// write a call of a body that the store does not hold, and a reading
    /// shows that its todo does not link. The checks of this command and of
    /// `--call` are a courtesy of the command line.
    ///
    /// Exit status:
    ///   0  the hash of the body is on the standard output
    ///   2  the command refused: a bad argument, a word that is no
    ///      identifier, a body that does not parse, a word in the body that
    ///      the store does not define or defines twice, the first `Defined`
    ///      of the store without `--start-definitions`, or a store that
    ///      cannot be read or written
    #[command(verbatim_doc_comment)]
    Define {
        /// The word: a letter, then letters, digits and `_`, and not 64
        /// lowercase hex characters.
        #[arg(value_name = "NAME")]
        name: String,
        /// The body, as one literal.
        #[arg(value_name = "BODY")]
        body: String,
        /// Write the first `Defined` of the store (see above).
        #[arg(long)]
        start_definitions: bool,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Append an `EffectsRevised`: what doing the todo does, in force from
    /// its instant on.
    ///
    /// EFFECTS is one literal of SPEC §4: `Open(moves=(…))` for a todo with
    /// no deadline, and `Due(deadline=…, moves=(…))` for a todo with a
    /// deadline. For example:
    ///
    ///   prodrome effects ship "Open(moves=(('release', Move(bound=AtLeast(level=1.0), likelihood=1.0)),))"
    ///
    /// The bound of a move is `Closes(share=S)`, which closes the share S of
    /// what is missing from the situation to 1, `AtLeast(level=L)`, which
    /// raises it to at least L, or `AtMost(level=L)`, which holds it at or
    /// below L.
    ///
    /// Each situation that the moves name is a todo. A todo that is the
    /// situation of another todo's effects has no price, and `list` puts it
    /// after the todos that have one. An open todo that no other todo moves
    /// raises itself, and its effects add the goals that it moves.
    /// `link` writes one goal, and keeps the others.
    ///
    /// Exit status:
    ///   0  the name of the object written is on the standard output
    ///   2  the command refused: a bad argument, effects that do not
    ///      parse, or a store that cannot be read or written
    ///   3  the store holds no todo with this id
    #[command(verbatim_doc_comment)]
    Effects {
        #[arg(value_name = "ID")]
        id: String,
        /// What doing the todo does, as one literal.
        #[arg(value_name = "EFFECTS")]
        effects: String,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Link a todo to a goal: write the level that the goal has once the todo
    /// is done.
    ///
    /// The command adds the goal to the effects of the todo, and keeps the
    /// other goals there. A second link to the same goal replaces the first.
    /// It writes nothing on the goal. LEVEL is a number from 0 to 1. The level
    /// of `--done` is above the level that the goal has now without this todo.
    /// The command stores it as the share of what is missing from the goal to 1
    /// that the todo closes, so the link keeps its gain when the level of the
    /// goal changes. `show` prints the levels that the share gives. For
    /// example:
    ///
    ///   prodrome link ship release --done 0.9
    ///   prodrome link ship release --done 0.9 --missed 0.1
    ///
    /// A todo with a deadline needs `--missed`: the level of the goal once the
    /// deadline passed with the todo not done. The deadline of the todo is the
    /// one of its function (`revise --deadline`) or of its effects. The link
    /// moves it into the effects, and it ends the function of the todo where
    /// the function states only a level or a deadline, and no other todo reads
    /// it. To change the deadline, run `revise --deadline` and then `link`, or
    /// run `effects`.
    ///
    /// A group has no link, because its level is the mean of its parts.
    ///
    /// Exit status:
    ///   0  the name of the last object written is on the standard output
    ///   2  the command refused: a link with no level, or with a level that is
    ///      not above the present one; a link from a group or to one; a todo
    ///      that is not open, or whose deadline passed; or a store that cannot
    ///      be read or written
    ///   3  the store holds no todo with one of the ids
    #[command(verbatim_doc_comment)]
    Link {
        #[arg(value_name = "ID")]
        id: String,
        #[arg(value_name = "GOAL")]
        goal: String,
        /// The level of the goal with the todo done.
        #[arg(long, value_name = "LEVEL")]
        done: Option<f64>,
        /// The level of the goal once the deadline of the todo passed with
        /// the todo not done.
        #[arg(long, value_name = "LEVEL")]
        missed: Option<f64>,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// Move the links that `migrate-links` wrote in the function of each goal
    /// into the effects of each todo.
    ///
    /// `migrate-links` of an earlier version wrote a goal as the mean of its
    /// level and of one mean of its links. For each such goal, this verb
    /// writes the level of the goal as its function, and writes each link in
    /// the effects of its todo. A goal whose links a later level replaced gets
    /// the links of its latest group back.
    ///
    /// A link with the offset 0 states no gain of the goal. The verb
    /// prints each such link as `GOAL<TODO`, writes nothing, and exits with the
    /// status 2. Write each one on one line of a file (`GOAL<TODO LEVEL`), with
    /// the level that the goal has with the todo done and no other work done
    /// since its judgment, and run the verb again with `--levels FILE`. The
    /// level is above the judged level of the goal.
    ///
    /// A link with the offset 1 says that the todo closes nothing. The verb
    /// does not write it, prints the count of these links, and prints each one
    /// whose todo is open. A line of FILE gives such a link a level.
    ///
    /// The verb prints counts, and the links that it cannot move: a link from
    /// a group, a link from a todo that this store does not hold, and a link
    /// with a weight that is not 1. It leaves the goal of such a link as it
    /// is.
    ///
    /// Exit status:
    ///   0  the counts are on the standard output
    ///   2  the command refused: a link with no level, a line of FILE that
    ///      names no such link, or a store that cannot be read or written
    #[command(verbatim_doc_comment)]
    MigrateWork {
        /// The level of each link with the offset 0 or 1, one `GOAL<TODO LEVEL` on
        /// each line.
        #[arg(long, value_name = "FILE")]
        levels: Option<PathBuf>,
        #[command(flatten)]
        stamp: Stamp,
    },

    /// The open todos at an instant, most urgent first.
    ///
    /// Where the store has one group that no group names, the root, each open
    /// todo that raises itself or another todo has a price against it, and the
    /// list is in the order of these prices. A todo that has no price, such as
    /// a goal or a group, comes after the todos that have one, and its number
    /// is its level: its own reading with the effect of the work that other
    /// todos finished or missed since its latest judgment. The header names
    /// the root. Where the store has no root, the number of each todo is its
    /// level.
    ///
    /// A todo whose references lead back to itself is on a loop: it reads `∅`,
    /// and its line ends with `[on a loop]`. A revise that removes a reference
    /// of the loop from the current spec of its todo ends the loop, and `show`
    /// names the todos to revise.
    ///
    /// With `--with DIR`, a todo priced as a todo of the store in DIR reads
    /// that todo. The list holds the todos of `--store` only. A reference to
    /// a store that no `--with` gives reads `∅`, and the line of a todo that
    /// waits on such a store, at any depth, ends with `[waits on a store not
    /// read]`.
    ///
    /// With `--json`, print one JSON object on one line, in the shape that the
    /// WebAssembly module's `entries` prints, with the open todos as its rows.
    /// The key `order` lists their ids, most urgent first. Where the store has
    /// one root, each row adds the key `price`: the number of the price column
    /// of the text, at full precision, or `null` for a row with no number. A
    /// program reads that object and not the text.
    ///
    /// Exit status:
    ///   0  the answer is on the standard output
    ///   2  the command refused: a bad argument, a store that cannot be
    ///      read, a directory that `--with` refuses, or, with `--json`, a
    ///      todo id that two prodromes of the store hold
    ///   4  with `--json` only: the store, or a store of `--with`, does not
    ///      verify (`prodrome verify` reports a finding), and nothing is
    ///      printed. The standard error names the findings and the
    ///      directory. Without `--json` the text is printed, and the status
    ///      is 0.
    #[command(verbatim_doc_comment)]
    List {
        /// The instant to fold at, ISO (`2026-09-09` or
        /// `2026-09-09T17:00:00`). Defaults to the machine's clock.
        #[arg(long, value_name = "ISO")]
        at: Option<String>,
        #[command(flatten)]
        with: With,
        /// Print JSON for a program, and not text for a person.
        #[arg(long)]
        json: bool,
        /// Follow the tree of the root: each group, headed by its rule and
        /// its reading, then its open members, most urgent first. A todo that
        /// no group names comes last. Without a group, the list is the
        /// list of the store. Not with `--json`.
        #[arg(long, conflicts_with = "json")]
        groups: bool,
    },

    /// One todo, as the folds see it at an instant.
    ///
    /// A todo whose references lead back to itself is on a loop: its price is
    /// `absent` (`∅`), and the price line shows the loop and the todos to
    /// revise. A revise that removes a reference of the loop from the current
    /// spec of its todo ends the loop. A step `read at another time` reads
    /// every spec that the next todo has had, so revise the todo before that
    /// step, and not the next todo.
    ///
    /// Where the store has one group that no group names, the root, the line
    /// `plan price` gives the price of the todo against it, as `list`
    /// prints it. For a group, the line `rule` gives its rule in words. The
    /// line `effects` gives the effects in force as the literal that
    /// `prodrome effects` takes, one line for each candidate of a conflict.
    /// A todo that no `effects` wrote moves nothing and has no such line.
    ///
    /// The line `spec` prints each call of a word by the word: `claim(0.7,
    /// 0.4)`, and not the expansion of its body. A call whose body no word
    /// names alone prints `WORD?(…)` where a word names it in a conflict, and
    /// `#HASH(…)`, with the first 8 characters of the hash, otherwise. The
    /// line `calls` says, for each body that the price calls, which word
    /// names it, or why none does. The line `stated` gives the words that
    /// write the todo's price again with `add` or `revise`: a call is written
    /// `--call` with the word where the word names the call's body now, and
    /// with the whole hash where it does not, and a price with no reference
    /// and no call that no shorter words write, such as a snapshot, is
    /// written `--term` with its print. For such a price, the line `priced
    /// by` gives the actor, the instant and the note of the write that the
    /// reading names, one line for each candidate of a conflict: the note of
    /// a snapshot says where the term came from. The line `waits on` gives each todo whose
    /// price this todo reads at the instant, and what that todo reads. The
    /// line `waited on by` names the todos that read this todo's price at
    /// the instant, in this store and in each store of `--with`. A todo of
    /// another store is named `GENESIS…/TODO`, with the first 8 characters
    /// of its genesis.
    ///
    /// With `--with DIR`, a todo priced as a todo of the store in DIR reads
    /// that todo. A reference to a store that no `--with` gives reads `∅`,
    /// and its line `waits on` says which store to give.
    ///
    /// With `--json`, print one JSON object on one line, in the shape that
    /// `list --json` prints, with this todo as its only row, and the key
    /// `priced_by`: the writes of the price that the reading names, each
    /// with its `actor`, `at` and `note`. The key `effects` lists the
    /// effects in force, each as the literal that `prodrome effects` takes.
    ///
    /// Exit status:
    ///   0  the answer is on the standard output
    ///   2  the command refused: a bad argument, a store that cannot be
    ///      read, a directory that `--with` refuses, or, with `--json`, a
    ///      todo id that two prodromes of the store hold
    ///   3  the store holds no todo with this id
    ///   4  with `--json` only: the store, or a store of `--with`, does not
    ///      verify (`prodrome verify` reports a finding), and nothing is
    ///      printed. The standard error names the findings and the
    ///      directory. Without `--json` the text is printed, and the status
    ///      is 0.
    #[command(verbatim_doc_comment)]
    Show {
        #[arg(value_name = "ID")]
        id: String,
        /// The instant to fold at, ISO. Defaults to the machine's clock.
        #[arg(long, value_name = "ISO")]
        at: Option<String>,
        #[command(flatten)]
        with: With,
        /// Print JSON for a program, and not text for a person.
        #[arg(long)]
        json: bool,
    },

    /// Check the store, changing nothing (§3): every object rehashes, every
    /// parent exists, no cycle, nothing in `objects/` that is not an object.
    ///
    /// Exit status:
    ///   0  the store verifies
    ///   1  the store does not verify: each finding is on the standard
    ///      output. A store that cannot be listed gives one finding, and
    ///      the status is 1.
    ///   2  the command refused: a bad argument
    #[command(verbatim_doc_comment)]
    Verify,

    /// `verify`, after moving every object file that fails its hash, and is
    /// no husk at the store's schema, out of `objects/` into `quarantine/`,
    /// so the store writes again (§3): its
    /// reads answer throughout, leaving such a file out, but every write
    /// refuses while one is there. The report names each one until it is
    /// restored from a replica.
    ///
    /// Exit status:
    ///   0  the store verifies, and no file was moved
    ///   1  a finding remains, or a file was moved: each is on the standard
    ///      output. A store that cannot be listed gives one finding, and
    ///      the status is 1.
    ///   2  the command refused: a bad argument
    #[command(verbatim_doc_comment)]
    Fsck,

    /// Attest the store: a `Snapshot` of its tips, chained to the last one,
    /// whose name commits to everything written so far (§3).
    ///
    /// Exit status:
    ///   0  the name of the snapshot is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    #[command(verbatim_doc_comment)]
    Snapshot,

    /// Write `index.json` in the store's directory: a JSON array of the
    /// names of every object that `objects/` holds, sorted (§3). A host
    /// that cannot list a directory serves the file, and `verify` reports
    /// the file when it differs from `objects/`. Run it again after each
    /// change to the store, and commit the file beside `objects/`.
    ///
    /// Exit status:
    ///   0  the file is written, and the number of its names is on the
    ///      standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    #[command(verbatim_doc_comment)]
    Manifest,

    /// Join a legacy store's heads into one `Woven` carrying no event. A
    /// store of changes has nothing to weave.
    ///
    /// Exit status:
    ///   0  the name of the new object, or a note that there is nothing to
    ///      weave, is on the standard output
    ///   2  the command refused: a bad argument, or a store that cannot be
    ///      read or written
    #[command(verbatim_doc_comment)]
    Weave,
}

/// The other stores that a reading reads, for the prices of the todos of
/// `--store` only.
#[derive(Debug, Args)]
pub struct With {
    /// The directory of a store whose todos the todos of `--store` are
    /// priced as. On `add` and `revise`, the reading of `--snapshot-of` and
    /// the check of a loop read it too. Give `--with` once for each store. Two directories of one
    /// store are read as one store, with their objects joined. The command
    /// refuses a directory that is no store, a legacy chain, and a copy of
    /// the store of `--store`.
    #[arg(long = "with", value_name = "DIR")]
    pub dirs: Vec<PathBuf>,
}

/// The three fields every write shares beyond the verb's own.
#[derive(Debug, Args)]
pub struct Stamp {
    /// Who is writing. Defaults to `$PRODROME_ACTOR`, then `$USER`.
    #[arg(long, value_name = "NAME", env = "PRODROME_ACTOR")]
    pub actor: Option<String>,
    /// The instant to STAMP ON the event, ISO. Defaults to the machine's
    /// clock. An event's `at` is data — the store has no clock — so a writer
    /// recording something that happened earlier says so here.
    #[arg(long, value_name = "ISO")]
    pub at: Option<String>,
    /// The event's note.
    #[arg(long, default_value = "", value_name = "TEXT")]
    pub note: String,
}

/// What a todo is worth as a function of time, in the seven forms a command
/// line can state: a constant, a decay onto a date, the price of other
/// todos, a call of a word of this store, the price of a todo as it stands
/// now, a term, or a group of todos.
///
/// A GROUP AND NOT SEVEN OPTIONS: `--priority`, `--deadline`, `--as`,
/// `--call`, `--snapshot-of`, `--term` and `--all-of` are seven ways to say
/// one thing,
/// and clap refuses two of them at once rather than this code choosing a
/// winner.
/// [`crate::price::Stated::of`] parses the group once into one sum.
///
/// The group holds the seven forms and not `--start`, `--end`,
/// `--lead-up-days`, `--arg`, `--weight` and `--offset`, which only refine
/// `--deadline`, `--call` and `--all-of`: each option names the group itself, and the group that clap
/// makes from those names takes at most one of them.
#[derive(Debug, Clone, Args)]
#[group(skip)]
pub struct Price {
    /// A constant fulfillment, 0–100, where LOW IS URGENT: 10 is
    /// life-threatening, 35–45 a real consequence within weeks, 70–85 a
    /// nice-to-have, 90+ parked.
    #[arg(long, group = "price", value_name = "N")]
    pub priority: Option<u8>,

    /// A date to decay onto, `YYYY-MM-DD`. The instant is 17:00 on that day.
    #[arg(long, group = "price", value_name = "YYYY-MM-DD")]
    pub deadline: Option<String>,

    /// Priced as the todo TODO: at every instant, this todo reads what
    /// TODO reads, with no write to this todo. TODO alone is a todo of this
    /// store. DIR/TODO is a todo of the store in the directory DIR, and
    /// GENESIS/TODO, with all 64 characters of the genesis, is a todo of the
    /// store with that genesis. The command stores the genesis, and never
    /// the directory. Give `--as` several times to price the todo as the
    /// most urgent of those todos.
    ///
    /// The command refuses a todo that the store does not hold, the todo
    /// itself, a todo named twice, this store named by a directory or a
    /// genesis, a directory that is no store or that is a legacy chain, a
    /// store in DIR that holds no TODO or holds it in two prodromes, and a
    /// price that puts the todo on a loop of references at the instant of
    /// the write, through this store and the stores that DIR names. It
    /// does not check GENESIS/TODO, and it says so on the standard error.
    #[arg(long = "as", group = "price", value_name = "[STORE/]TODO")]
    pub priced_as: Vec<String>,

    /// Priced by a call of the word NAME, which `define` gave this store,
    /// or of the body whose hash is HASH (all 64 characters). The call holds
    /// the hash of the body that NAME names now, so a later `define` of NAME
    /// changes nothing that this write writes, and the standard error names
    /// that hash (`claim = 2d9accbc…`). Give one `--arg` for each parameter
    /// of the body.
    ///
    /// The command refuses a word that the store does not define, a word
    /// that two writers defined without seeing each other (it prints both
    /// hashes), a word that only an untrusted writer defines, a body that
    /// the store does not hold, and a call that does not fit its body: a
    /// wrong count of `--arg`, a value that its sort refuses, or a call
    /// whose expansion a field refuses. The store itself refuses none of
    /// these: the check is a courtesy of the command line.
    #[arg(long, group = "price", value_name = "NAME|HASH")]
    pub call: Option<String>,

    /// Priced as the todo TODO is priced now, and never again as it
    /// changes: the command reads the price of TODO over all of time, as
    /// `show` reads it at the write's instant, and writes it as one term
    /// with no reference and no call. TODO alone is a todo of this store,
    /// and DIR/TODO is a todo of the store in the directory DIR. A later
    /// write to TODO, to a todo that TODO reads, or a `define` changes
    /// nothing that this write wrote, and a reader that does not hold the
    /// other store reads the same price. The note of the write says where
    /// the term came from (`snapshot of TODO as read at ISO`). This is not
    /// the verb `snapshot`, which attests a store.
    ///
    /// The command refuses a todo that the store does not hold, a todo of
    /// another store named by its genesis (give its directory), a
    /// directory that `--as` refuses, and a price that has no term at every
    /// instant: a todo that does not link or is on a loop at some instant,
    /// a term deeper than 192 levels, a term with an instant outside the
    /// years 1 to 9999, and an event that a reader of the store could not
    /// parse. Each refusal names the instants and what to type instead.
    #[arg(long = "snapshot-of", group = "price", value_name = "[DIR/]TODO")]
    pub snapshot_of: Option<String>,

    /// A group: this todo is priced as all of the todos TODO,… Each member
    /// is a todo of this store that the store holds. The weakest member
    /// counts most (a mean of exponent -4, or the exponent of `--exponent`).
    /// On `revise`, the todos are added to the group that the todo is now,
    /// and a member that the group holds takes the new `--weight` and
    /// `--offset`. On a todo that is not a group, the group holds only these
    /// members. `list` prices every todo against the one group that no group
    /// names, the root.
    #[arg(
        long = "all-of",
        group = "price",
        value_name = "TODO,…",
        value_delimiter = ','
    )]
    pub all_of: Vec<String>,

    /// How much each todo of `--all-of` counts beside the other members: a
    /// number above 0, 1 by default. Only with `--all-of`.
    #[arg(long, requires = "all_of", value_name = "W")]
    pub weight: Option<f64>,

    /// The least that each todo of `--all-of` reads to the group, 0 to 1,
    /// 0 by default: the group reads `d + (1 - d)·x` where the todo reads
    /// `x`. A todo of offset 0.3 never pulls the group below 0.3. Only with
    /// `--all-of`.
    #[arg(long, requires = "all_of", value_name = "D")]
    pub offset: Option<f64>,

    /// The exponent of the mean of the group of `--all-of`, from -32 to 0,
    /// -4 by default ("all of"). The lower the exponent, the more the
    /// weakest member counts. At 0, the geometric mean ("most of"), a strong
    /// member makes up for a weak one, and the readings of the members
    /// multiply. On `revise` of a group, the group takes this exponent, and
    /// without `--exponent` it keeps its own. The command refuses an
    /// exponent outside -32 to 0. Only with `--all-of`.
    #[arg(
        long,
        requires = "all_of",
        allow_negative_numbers = true,
        value_name = "P"
    )]
    pub exponent: Option<f64>,

    /// Priced by the term TERM, written in the grammar of SPEC §2, such as
    /// `Flat(value=0.705)`. The term holds no reference and no call: to
    /// read another todo give `--as`, `--snapshot-of` or `--call`. The line
    /// `stated` of `show` gives this form for a price that no shorter words
    /// write, such as a snapshot.
    #[arg(long, group = "price", value_name = "TERM")]
    pub term: Option<String>,

    /// One argument of `--call`, read by the sort of its parameter: a
    /// number for `unit` (0 to 1) and `real`; an ISO instant for `instant`;
    /// whole days (`3d`) or hours (`12h`) for `span`; a todo id for
    /// `entity`. For `term`, a number writes `Flat`, a todo id writes `Ref`,
    /// and `STORE/TODO` writes `RefIn`, as `--as` reads them. A text that
    /// reads as a number is a number; `todo:ID` writes `Ref` of a todo whose
    /// id reads as a number, such as `todo:12`. Give `--arg` once for each
    /// parameter, in order. Only with `--call`.
    #[arg(
        long = "arg",
        value_name = "V",
        requires = "call",
        allow_hyphen_values = true
    )]
    pub args: Vec<String>,

    /// Fulfillment before the lead-up begins, 0–98. Only with `--deadline`.
    #[arg(long, default_value_t = Price::DEFAULT_START, value_name = "N")]
    pub start: u8,

    /// Fulfillment at the deadline and after it, 0–100. Only with
    /// `--deadline`.
    #[arg(long, default_value_t = Price::DEFAULT_END, value_name = "N")]
    pub end: u8,

    /// How many days before the deadline the decay begins. Only with
    /// `--deadline`.
    #[arg(long, default_value_t = Price::DEFAULT_LEAD_UP_DAYS, value_name = "DAYS")]
    pub lead_up_days: f64,
}

impl Price {
    /// The defaults a deadline takes, named once so that `/price … --deadline`
    /// on an issue and `--deadline` here write the same decay.
    pub const DEFAULT_START: u8 = 55;
    pub const DEFAULT_END: u8 = 5;
    pub const DEFAULT_LEAD_UP_DAYS: f64 = 3.0;
}

/// The form of `revise` that takes members out of a group. It is a form of
/// the group `price`, so clap refuses it beside any other form, but it is
/// not a field of [`Price`], because `add` has no group to take members
/// from.
#[derive(Debug, Clone, Args)]
#[group(skip)]
pub struct Removal {
    /// Priced as the group that the todo is now, without the todos TODO,…
    /// The members that stay keep their weights, offsets and order, and the
    /// exponent does not change. The command refuses a todo that is not a
    /// group, a todo that the group does not hold, a todo named twice, and a
    /// removal that leaves no member. To end a group, give another form.
    #[arg(long, group = "price", value_name = "TODO,…", value_delimiter = ',')]
    pub without: Vec<String>,
}
