//! The forms in which a person states a price on the command line, as §7
//! terms, and the one place an instant is read.

use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;

use prodrome::event::{Hash, TodoId};
use prodrome::fpl::{
    self, datetime_of, delta_from_hours, instant_of, mk_decay, mk_flat, mk_least, mk_ref,
    mk_ref_in, Closed, Delta, Instant,
};
use prodrome::group::{Edge, Group, Referent, ALL_OF};
use prodrome::literal::Datetime;
use prodrome::names::Unresolved;
use prodrome::term::{mk_call, Argument, KernelF, Sort, Term, TermF};
use prodrome::word::Word;
use prodrome::words::{self, Words};

use crate::command::Price;
use crate::Error;

/// THE SCALE. A priority is a percentage of fulfillment, so LOW IS URGENT —
/// the number a person types and the value the fold computes are the same
/// number, and there is no second scale to invert.
const SCALE: f64 = 100.0;

/// The hour a `--deadline` day means. A date is not an instant, and picking
/// one here — once, stated — is better than every caller picking midnight and
/// then wondering why a Tuesday deadline bit on Monday night.
const DEADLINE_HOUR: u32 = 17;

/// A price as a person states it: one of the forms of the group `price`.
///
/// The command line parses the group once into this sum, and a write reads
/// the term from it ([`Stated::term`]). `show` prints the words of a stored
/// spec ([`Stated::of_term`]), and the words write that spec again.
#[derive(Debug, Clone, PartialEq)]
pub enum Stated {
    /// `--priority N`: a constant fulfillment.
    Priority(Percent),
    /// `--deadline DAY`, with its `--start`, `--end` and `--lead-up-days`:
    /// a decay onto a date.
    Deadline(Deadline),
    /// `--as TODO` or `--as STORE/TODO`, once: the price of another todo,
    /// at every instant. It writes `Ref(todo)` for a todo of this store,
    /// and `RefIn(genesis, todo)` for a todo of another store.
    As(Target),
    /// `--as A --as B …`: the most urgent of two or more todos. It writes
    /// `Least` of their references, sorted as [`Target`] sorts.
    MostUrgentOf(Several),
    /// `--call WORD --arg V …`: a call of a body of the store, with each
    /// argument read by the sort of its parameter. It writes
    /// `Call(definition=HASH, args=(…))`, which `mk_call` built against the
    /// bodies of the store.
    Call(Called),
    /// `--snapshot-of TODO` or `--snapshot-of DIR/TODO`: the price of
    /// another todo over all of time, as the command read it at the write,
    /// as one term with no reference and no call (SPEC §7.2, "A
    /// snapshot").
    Snapshot(Taken),
    /// `--all-of A,B,C`, with its `--weight`, `--offset` and `--exponent`,
    /// or `--without A,B`: a group, a weighted mean over references to its
    /// members. With `--all-of`, it holds the members of the group that the
    /// todo is now, and the members that the command names. With
    /// `--without`, it holds the members of that group except the members
    /// that the command names.
    Group(Group),
    /// `--term TERM`: a term with no reference and no call, as its literal
    /// writes it.
    Term(Term),
}

/// A snapshot that the command line took: the todo that it read, the
/// instant of the reading, the term, and the first write that the stores
/// hold, to a todo that the snapshot read, dated after the reading, where
/// there is one.
#[derive(Debug, Clone, PartialEq)]
pub struct Taken {
    of: Target,
    at: Datetime,
    term: Term,
    later: Option<Later>,
}

/// A write that the stores hold and that a reading at an instant leaves
/// out, because it is dated after that instant: the todo, as a reader names
/// it, and the write's instant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Later {
    pub todo: String,
    pub at: Datetime,
}

impl Taken {
    /// The snapshot `term` of the todo `of`, read at `at`, beside the
    /// first write dated after `at` that it leaves out.
    #[must_use]
    pub fn new(of: Target, at: Datetime, term: Term, later: Option<Later>) -> Taken {
        Taken {
            of,
            at,
            term,
            later,
        }
    }
}

/// A call that the command line built: what `--call` named, the call, and
/// the todos that its arguments name.
#[derive(Debug, Clone, PartialEq)]
pub struct Called {
    callee: Callee,
    words: Vec<String>,
    term: Term,
    /// The todos that the term arguments name, as `--as` names them.
    targets: Vec<Target>,
    /// The todos that the entity arguments name.
    entities: Vec<TodoId>,
}

/// What `--call` names: a word of the store, or the hash of a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callee {
    Word(Word),
    Hash(Hash),
}

impl fmt::Display for Callee {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Callee::Word(word) => write!(f, "{word}"),
            Callee::Hash(hash) => write!(f, "{hash}"),
        }
    }
}

/// A todo whose price a price reads: a todo of the store that the write
/// goes to, or a todo of another store, named by the store's genesis.
///
/// The order is the order of the members of a `Least`: every todo of this
/// store first, by id, and then the todos of other stores, by genesis and
/// then by id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// A todo of this store. It writes `Ref(todo)`.
    Here(TodoId),
    /// A todo of the store with this genesis. It writes `RefIn(genesis,
    /// todo)`.
    There(Hash, TodoId),
}

/// The value of one `--as`, as the person typed it. The command line
/// resolves a value to a [`Target`] once, at the edge, where it can open a
/// directory ([`Stated::of`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// `TODO`: a todo of this store.
    Here(TodoId),
    /// `GENESIS/TODO`, with all 64 lowercase hex characters of the genesis.
    Genesis(Hash, TodoId),
    /// `DIR/TODO`: a todo of the store in the directory `DIR`.
    Dir(PathBuf, TodoId),
}

/// A whole percentage, 0–100.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percent(u8);

/// A decay onto 17:00 of a day, from `start` until `lead_up_days` before it,
/// to `end` at the day and after it. `lead_up_days` is positive and finite.
#[derive(Debug, Clone, PartialEq)]
pub struct Deadline {
    day: chrono::NaiveDate,
    start: Percent,
    end: Percent,
    lead_up_days: f64,
}

/// Two or more distinct todos, in the order of [`Target`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Several(BTreeSet<Target>);

impl Percent {
    /// `n` as a percentage. `flag` names the option in the refusal.
    fn new(flag: &str, n: u8) -> Result<Percent, Error> {
        if n > 100 {
            return Err(Error::Usage(format!("{flag} must be 0–100, got {n}")));
        }
        Ok(Percent(n))
    }

    fn fulfillment(self) -> f64 {
        f64::from(self.0) / SCALE
    }

    /// The whole percentage nearest to `fulfillment`, where it is in
    /// [0, 100]. [`Stated::of_term`] compares the term that it writes with
    /// the stored one, so the nearest percentage is enough.
    fn nearest(fulfillment: f64) -> Option<Percent> {
        let n = (fulfillment * SCALE).round();
        // `n` is a whole number in [0, 100], so the cast is exact.
        (0.0..=SCALE).contains(&n).then_some(Percent(n as u8))
    }
}

impl Deadline {
    fn end_date(&self) -> Instant {
        self.day.and_time(chrono::NaiveTime::MIN) + delta_from_hours(f64::from(DEADLINE_HOUR))
    }

    /// The deadline whose term is nearest to a decay with these fields:
    /// the day of `end_date`, and `lead_up` in days.
    fn nearest(start: f64, end: f64, end_date: Instant, lead_up: Delta) -> Option<Deadline> {
        let micros = lead_up.num_microseconds()?;
        // A span of a term fits in 64 bits of microseconds. The division can
        // round, and `Stated::of_term` compares the term written after.
        let lead_up_days = micros as f64 / 86_400_000_000.0;
        Some(Deadline {
            day: end_date.date(),
            start: Percent::nearest(start)?,
            end: Percent::nearest(end)?,
            lead_up_days,
        })
    }
}

impl Several {
    fn targets(&self) -> impl Iterator<Item = &Target> {
        self.0.iter()
    }
}

impl Target {
    /// The term of a reference to this todo.
    fn term(&self) -> Result<Term, Error> {
        Ok(match self {
            Target::Here(id) => mk_ref(id.as_str().to_owned())?,
            Target::There(genesis, id) => mk_ref_in(genesis.to_hex(), id.as_str().to_owned())?,
        })
    }

    /// The target of a reference term, where the term is a `Ref`, or a
    /// `RefIn` whose store is a genesis.
    fn of_term(term: &Term) -> Option<Target> {
        match term.out() {
            TermF::Ref {
                store: None,
                entity,
            } => Some(Target::Here(TodoId::new(entity.as_str()).ok()?)),
            TermF::Ref {
                store: Some(store),
                entity,
            } => Some(Target::There(
                Hash::new(store.as_str()).ok()?,
                TodoId::new(entity.as_str()).ok()?,
            )),
            TermF::Kernel(_) | TermF::Call { .. } => None,
        }
    }
}

/// The words of a target, as `--as` takes them: the id for a todo of this
/// store, and `GENESIS/TODO` with the whole genesis for a todo of another.
impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Here(id) => write!(f, "{id}"),
            Target::There(genesis, id) => write!(f, "{}/{id}", genesis.to_hex()),
        }
    }
}

impl Named {
    /// One value of `flag`, `--as` or `--arg`. `todo:ID` names the todo
    /// `ID` of this store, also where `ID` reads as a number
    /// ([`words::TODO_PREFIX`]). Otherwise the text splits at its last `/`,
    /// because a todo id holds no `/`. The part after it is the todo. The
    /// part before it is a genesis where it is exactly 64 lowercase hex
    /// characters, and the path of a store directory otherwise.
    ///
    /// # Errors
    ///
    /// A todo that is no todo id.
    pub fn parse(flag: &str, text: &str) -> Result<Named, Error> {
        let todo =
            |id: &str| TodoId::new(id).map_err(|why| Error::Usage(format!("{flag} {text}: {why}")));
        if let Some(id) = text.strip_prefix(words::TODO_PREFIX) {
            return Ok(Named::Here(todo(id)?));
        }
        let Some((store, id)) = text.rsplit_once('/') else {
            return Ok(Named::Here(todo(text)?));
        };
        let id = todo(id)?;
        // `Hash::new` takes exactly 64 lowercase hex characters.
        if let Ok(genesis) = Hash::new(store) {
            return Ok(Named::Genesis(genesis, id));
        }
        // `/x` names the todo `x` of the store at the root directory.
        let dir = if store.is_empty() { "/" } else { store };
        Ok(Named::Dir(PathBuf::from(dir), id))
    }

    /// The todo that the value names, in whichever store.
    pub fn todo(&self) -> &TodoId {
        match self {
            Named::Here(id) | Named::Genesis(_, id) | Named::Dir(_, id) => id,
        }
    }
}

impl Stated {
    /// `--priority n`.
    ///
    /// # Errors
    ///
    /// A percentage above 100.
    pub fn priority(n: u8) -> Result<Stated, Error> {
        Ok(Stated::Priority(Percent::new("--priority", n)?))
    }

    /// `--priority n` on a todo that is a group: the group with its judged
    /// row at `n` percent, in place of the row that it holds, and with the
    /// same members.
    ///
    /// # Errors
    ///
    /// A percentage above 100.
    pub fn judge(group: &Group, n: u8) -> Result<Stated, Error> {
        let percent = Percent::new("--priority", n)?;
        Ok(Stated::Group(group.judging(percent.fulfillment())?))
    }

    /// `--deadline day --start start --end end --lead-up-days lead_up_days`.
    ///
    /// # Errors
    ///
    /// A day that is not `YYYY-MM-DD`, a percentage above 100, or a lead-up
    /// that is not positive.
    pub fn deadline(day: &str, start: u8, end: u8, lead_up_days: f64) -> Result<Stated, Error> {
        if !(lead_up_days.is_finite() && lead_up_days > 0.0) {
            return Err(Error::Usage(format!(
                "--lead-up-days must be positive, got {lead_up_days}"
            )));
        }
        Ok(Stated::Deadline(Deadline {
            day: deadline_day(day)?,
            start: Percent::new("--start", start)?,
            end: Percent::new("--end", end)?,
            lead_up_days,
        }))
    }

    /// The price that the group `price` states, or `None` where it states
    /// none.
    ///
    /// Clap has already refused two forms at once (the group `price`), so
    /// the order of the arms is a choice and not a precedence. One `--as`
    /// is [`Stated::As`], and two or more are [`Stated::MostUrgentOf`].
    /// `resolve` gives the target of each value of `--as` (`--as` in the
    /// text of the refusal), and of each `STORE/TODO` of an `--arg` of sort
    /// `term`. It is where the command line opens a store directory and
    /// checks the value. A todo named twice is refused, in any two forms
    /// that name it, because the second `--as` changes nothing. `words`
    /// gives the names and the bodies that `--call` reads ([`Stated::call`]).
    /// `take` takes the snapshot of the target of `--snapshot-of`, which
    /// `resolve` gives first: it is where the command line reads the stores.
    ///
    /// # Errors
    ///
    /// A percentage above 100, a day that is not `YYYY-MM-DD`, a lead-up
    /// that is not positive, a `--as` that is no todo id, a refusal of
    /// `resolve`, a todo named twice, a refusal of [`Stated::call`], of
    /// `take` or of [`Stated::literal`].
    pub fn of(
        price: &Price,
        words: &Words<'_>,
        base: Option<&Group>,
        mut resolve: impl FnMut(&'static str, &str, Named) -> Result<Target, Error>,
        take: impl FnOnce(&str, Target) -> Result<Taken, Error>,
    ) -> Result<Option<Stated>, Error> {
        // Clap takes `requires = "all_of"` as met by any form of the group
        // `price`, so the exponent of another form is refused here.
        if price.exponent.is_some() && price.all_of.is_empty() {
            return Err(Error::usage(
                "--exponent is the exponent of the group of --all-of, so give --all-of with it",
            ));
        }
        if let Some(text) = price.snapshot_of.as_deref() {
            let target = resolve("--snapshot-of", text, Named::parse("--snapshot-of", text)?)?;
            return take(text, target).map(|taken| Some(Stated::Snapshot(taken)));
        }
        if let Some(text) = price.term.as_deref() {
            return Stated::literal(text).map(Some);
        }
        if !price.all_of.is_empty() {
            return Stated::group(price, base).map(Some);
        }
        match (
            price.priority,
            price.deadline.as_deref(),
            &price.priced_as[..],
            price.call.as_deref(),
        ) {
            (Some(n), _, _, _) => match base {
                Some(group) => Stated::judge(group, n).map(Some),
                None => Stated::priority(n).map(Some),
            },
            (None, Some(day), _, _) => {
                Stated::deadline(day, price.start, price.end, price.lead_up_days).map(Some)
            }
            (None, None, [], None) => Ok(None),
            (None, None, [], Some(callee)) => {
                Stated::call(callee, &price.args, words, &mut resolve).map(Some)
            }
            (None, None, [one], _) => Ok(Some(Stated::As(resolve(
                "--as",
                one,
                Named::parse("--as", one)?,
            )?))),
            (None, None, several, _) => {
                let mut targets = BTreeSet::new();
                for text in several {
                    let named = resolve("--as", text, Named::parse("--as", text)?)?;
                    if targets.contains(&named) {
                        return Err(Error::Usage(format!(
                            "--as {named} is given twice, and the second changes nothing; give --as {named} once"
                        )));
                    }
                    targets.insert(named);
                }
                Ok(Some(Stated::MostUrgentOf(Several(targets))))
            }
        }
    }

    /// `--all-of`: the group that holds the members of `base`, the group that
    /// the todo is now, and the todos that the command names, each with the
    /// `--weight` and the `--offset` of the command. The exponent is the
    /// `--exponent` of the command, else the exponent of `base`. Where the
    /// todo is no group, `base` is `None`, and the group holds only the named
    /// todos, with the rule "all of" where the command gives no exponent.
    ///
    /// # Errors
    ///
    /// A todo id that is no id, a todo named twice, a weight that is not
    /// finite and above 0, an offset outside `[0, 1]`, and an exponent
    /// outside `[-32, 0]`.
    pub fn group(price: &Price, base: Option<&Group>) -> Result<Stated, Error> {
        let edges = price
            .all_of
            .iter()
            .map(|text| {
                Ok(Edge {
                    member: Referent::Here(TodoId::new(text.as_str())?),
                    weight: price.weight.unwrap_or(1.0),
                    offset: price.offset.unwrap_or(0.0),
                })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        let group = match (base, price.exponent) {
            (Some(base), None) => base.with(edges),
            (Some(base), Some(exponent)) => base
                .with(edges)
                .and_then(|group| group.with_exponent(exponent)),
            (None, exponent) => Group::new(exponent.unwrap_or(ALL_OF), edges),
        };
        group.map(Stated::Group).map_err(|why| {
            let flag = match price.exponent {
                Some(exponent) if !(-32.0..=0.0).contains(&exponent) => {
                    format!("--exponent {exponent}")
                }
                Some(_) | None => format!("--all-of {}", price.all_of.join(",")),
            };
            Error::Usage(format!("{flag}: {why}"))
        })
    }

    /// `--without`: the group `base`, the group that the todo is now,
    /// without the todos that the command names. Where the todo is no group,
    /// `base` is `None`.
    ///
    /// # Errors
    ///
    /// A todo that is no group, a todo id that is no id, and a refusal of
    /// [`Group::without`].
    pub fn without(without: &[String], base: Option<&Group>) -> Result<Stated, Error> {
        let flag = format!("--without {}", without.join(","));
        let Some(base) = base else {
            return Err(Error::Usage(format!(
                "{flag}: the todo is not a group, so it has no member to take out; give --all-of to make it one"
            )));
        };
        let members = without
            .iter()
            .map(|text| Ok(Referent::Here(TodoId::new(text.as_str())?)))
            .collect::<Result<Vec<_>, Error>>()?;
        base.without(&members)
            .map(Stated::Group)
            .map_err(|why| Error::Usage(format!("{flag}: {why}")))
    }

    /// `--term text`: the term that `text` writes, where it holds no
    /// reference and no call.
    ///
    /// # Errors
    ///
    /// A text that does not parse as a term, and a term that holds a
    /// reference or a call, with the form to give instead.
    pub fn literal(text: &str) -> Result<Stated, Error> {
        let term =
            fpl::parse_term(text).map_err(|why| Error::Usage(format!("--term {text}: {why}")))?;
        let nests = fpl::nesting(&term);
        if nests > fpl::TERM_NESTING {
            return Err(Error::Usage(format!(
                "--term {text}: the term nests {nests} levels deep, and a reader of the store parses the term of an event to {} levels",
                fpl::TERM_NESTING
            )));
        }
        match Closed::of(&term) {
            Some(_) => Ok(Stated::Term(term)),
            None => Err(Error::Usage(format!(
                "--term {text}: the term holds a reference or a call; to read another todo at every instant, give --as or --call, and to take its price as it stands now, give --snapshot-of"
            ))),
        }
    }

    /// `--call callee --arg args…`: the call of the body that `callee`
    /// names, a word of `words` or a hash, with each of `args` read by the
    /// sort of its parameter, built by `mk_call` against the
    /// bodies of `words`. This is the courtesy check of the command line:
    /// the store itself refuses no call.
    ///
    /// # Errors
    ///
    /// A word that the store does not define, defines twice without one
    /// writer seeing the other, or defines only by a writer whom the policy
    /// does not trust; a body that the store does not hold; a wrong count of
    /// arguments; an argument that its sort does not read; and the finding
    /// of `mk_call`, in the library's words.
    pub fn call(
        callee: &str,
        args: &[String],
        words: &Words<'_>,
        resolve: &mut impl FnMut(&'static str, &str, Named) -> Result<Target, Error>,
    ) -> Result<Stated, Error> {
        let refused = |why: String| Error::Usage(format!("--call {callee}: {why}"));
        let (callee, hash) = match Hash::new(callee) {
            Ok(hash) => (Callee::Hash(hash), hash),
            Err(_) => {
                let word = Word::new("--call", callee)?;
                let hash = *words
                    .named
                    .resolve(&word)
                    .map_err(|why| refused(unresolved(&word, why, "give --call")))?;
                (Callee::Word(word), hash)
            }
        };
        let Some(body) = words.bodies().get(&hash) else {
            return Err(refused(format!(
                "the store holds no body {hash}; define it first with `prodrome define <NAME> '<a body>'`"
            )));
        };
        let sorts = body.sorts();
        if sorts.len() != args.len() {
            let names: Vec<&str> = sorts.iter().map(|sort| sort.name()).collect();
            return Err(refused(format!(
                "the body takes {} argument{} ({}), and {} --arg {} given; give one --arg for each, in order",
                sorts.len(),
                if sorts.len() == 1 { "" } else { "s" },
                names.join(", "),
                args.len(),
                if args.len() == 1 { "was" } else { "were" }
            )));
        }
        let mut targets = Vec::new();
        let mut entities = Vec::new();
        let mut built = Vec::with_capacity(args.len());
        for (index, (sort, text)) in sorts.iter().zip(args).enumerate() {
            let arg = argument(index, *sort, text, resolve)?;
            match &arg {
                Read::Target(target) => targets.push(target.clone()),
                Read::Entity(id) => entities.push(id.clone()),
                Read::Value(_) => {}
            }
            built.push(arg.into_argument()?);
        }
        let term = mk_call(words.bodies(), hash, built).map_err(|finding| {
            Error::Usage(format!(
                "--call {callee}: nothing was written: {}",
                words.finding(&finding)
            ))
        })?;
        Ok(Stated::Call(Called {
            callee,
            words: args.to_vec(),
            term,
            targets,
            entities,
        }))
    }

    /// The term that a write stores for this price.
    ///
    /// # Errors
    ///
    /// A term that its smart constructor refuses. The checks of
    /// [`Stated::of`] admit only values that the constructors take.
    pub fn term(&self) -> Result<Term, Error> {
        Ok(match self {
            Stated::Priority(n) => mk_flat(n.fulfillment())?,
            Stated::Deadline(deadline) => mk_decay(
                deadline.start.fulfillment(),
                deadline.end.fulfillment(),
                deadline.end_date(),
                delta_from_hours(deadline.lead_up_days * 24.0),
                None,
            )?,
            Stated::As(target) => target.term()?,
            Stated::MostUrgentOf(targets) => mk_least(
                targets
                    .targets()
                    .map(Target::term)
                    .collect::<Result<_, _>>()?,
            )?,
            Stated::Call(called) => called.term.clone(),
            Stated::Group(group) => group.term().clone(),
            Stated::Snapshot(taken) => taken.term.clone(),
            Stated::Term(term) => term.clone(),
        })
    }

    /// The note of the write of this price, after the note `note` that the
    /// writer gave: for a snapshot, where the term came from (`snapshot of
    /// TODO as read at ISO`), because the term holds no reference that
    /// says so; for any other form, `note` itself.
    #[must_use]
    pub fn noted(&self, note: &str) -> String {
        match self {
            Stated::Snapshot(taken) => {
                let source = format!("snapshot of {} as read at {}", taken.of, iso(taken.at));
                match note {
                    "" => source,
                    note => format!("{source}; {note}"),
                }
            }
            Stated::Priority(_)
            | Stated::Deadline(_)
            | Stated::As(_)
            | Stated::MostUrgentOf(_)
            | Stated::Call(_)
            | Stated::Group(_)
            | Stated::Term(_) => note.to_owned(),
        }
    }

    /// The words that write `term` again, or `None` where no words write
    /// exactly `term`: a term of another shape, a number that is not a
    /// whole percentage, a decay that does not end at 17:00, a `RefIn`
    /// whose store is not a genesis, a `Least` whose members are not
    /// distinct references in the order of [`Target`], or a call that the
    /// command line refuses under `words` or whose arguments have no words
    /// ([`words::words`]).
    ///
    /// The words of a call name the word whose register reads the call's
    /// body now, alone, and give the whole hash where no word does. So
    /// after a later `define` of the word, the words still write the call
    /// that is stored.
    ///
    /// A term with no reference and no call that no other words write has
    /// the words `--term` with its print, where the print parses to the
    /// term: a snapshot has these words.
    #[must_use]
    pub fn of_term(term: &Term, words: &Words<'_>) -> Option<Stated> {
        Stated::shorter(term, words).or_else(|| {
            Closed::of(term)?;
            let again = fpl::parse_term(&fpl::print_term(term)).ok()?;
            (again == *term).then_some(Stated::Term(again))
        })
    }

    /// The words of a form other than `--term` that write `term` again.
    fn shorter(term: &Term, words: &Words<'_>) -> Option<Stated> {
        let stated = match term.out() {
            TermF::Kernel(KernelF::Flat { value }) => Stated::Priority(Percent::nearest(*value)?),
            TermF::Kernel(KernelF::Decay {
                start,
                end,
                end_date,
                lead_up,
                start_date: None,
            }) => Stated::Deadline(Deadline::nearest(*start, *end, *end_date, *lead_up)?),
            TermF::Ref { .. } => Stated::As(Target::of_term(term)?),
            TermF::Kernel(KernelF::Least { terms }) => {
                let targets = terms
                    .iter()
                    .map(Target::of_term)
                    .collect::<Option<BTreeSet<Target>>>()?;
                // One `--as` writes the reference itself, so a `Least` of
                // one member, or of a member twice, has no words.
                if targets.len() < 2 || targets.len() != terms.len() {
                    return None;
                }
                Stated::MostUrgentOf(Several(targets))
            }
            TermF::Call { definition, .. } => {
                let callee = match words.named.reads_alone(definition) {
                    Some(name) => name.as_str().to_owned(),
                    None => definition.to_hex(),
                };
                let args = words::words(term)?;
                // The words name no directory, so no directory is opened.
                Stated::call(&callee, &args, words, &mut |_, _, named| match named {
                    Named::Here(id) => Ok(Target::Here(id)),
                    Named::Genesis(genesis, id) => Ok(Target::There(genesis, id)),
                    Named::Dir(..) => Err(Error::usage("no directory")),
                })
                .ok()?
            }
            // No words write these constructs.
            TermF::Kernel(
                KernelF::Decay {
                    start_date: Some(_),
                    ..
                }
                | KernelF::Curve { .. }
                | KernelF::Conj { .. }
                | KernelF::Mean { .. }
                | KernelF::Offset { .. }
                | KernelF::Gate { .. }
                | KernelF::Shift { .. }
                | KernelF::Within { .. }
                | KernelF::Importance { .. }
                | KernelF::After { .. }
                | KernelF::Recur { .. }
                | KernelF::Periodic { .. }
                | KernelF::Piecewise(_)
                | KernelF::OffsetBy { .. }
                | KernelF::Absent,
            ) => return None,
        };
        (stated.term().ok()? == *term).then_some(stated)
    }

    /// The todos that the price reads, in the order of [`Target`]: none
    /// for a number, a decay, a snapshot or a term, which hold no
    /// reference.
    pub fn references(&self) -> Vec<&Target> {
        match self {
            Stated::Priority(_)
            | Stated::Deadline(_)
            | Stated::Group(_)
            | Stated::Snapshot(_)
            | Stated::Term(_) => Vec::new(),
            Stated::As(target) => vec![target],
            Stated::MostUrgentOf(targets) => targets.targets().collect(),
            Stated::Call(called) => called.targets.iter().collect(),
        }
    }

    /// The todos of this store that the entity arguments of a call name, or
    /// that a group names as its members: none for the other forms.
    pub fn entities(&self) -> Vec<&TodoId> {
        match self {
            Stated::Priority(_)
            | Stated::Deadline(_)
            | Stated::As(_)
            | Stated::MostUrgentOf(_)
            | Stated::Snapshot(_)
            | Stated::Term(_) => Vec::new(),
            Stated::Call(called) => called.entities.iter().collect(),
            Stated::Group(group) => group
                .edges()
                .iter()
                .filter_map(|edge| match &edge.member {
                    Referent::Here(todo) => Some(todo),
                    Referent::In { .. } => None,
                })
                .collect(),
        }
    }

    /// One line for each word that the words of the price resolved to a
    /// hash, for the standard error, so that a writer sees which body a
    /// word names now: `claim = 2d9accbc…`. For a snapshot, one line for the
    /// first write that the reading left out because it is dated after the
    /// reading.
    pub fn resolved(&self) -> Vec<String> {
        match self {
            Stated::Snapshot(Taken {
                of,
                at,
                later: Some(later),
                ..
            }) => vec![format!(
                "--snapshot-of {of}: the store holds a write to {} dated {}, after {}, the instant of the snapshot; the snapshot does not hold it; give --at {} to take it",
                later.todo,
                iso(later.at),
                iso(*at),
                iso(later.at)
            )],
            Stated::Call(Called {
                callee: Callee::Word(word),
                term,
                ..
            }) => match term.out() {
                TermF::Call { definition, .. } => {
                    vec![format!("{word} = {}", words::short(definition))]
                }
                TermF::Kernel(_) | TermF::Ref { .. } => Vec::new(),
            },
            Stated::Priority(_)
            | Stated::Deadline(_)
            | Stated::As(_)
            | Stated::MostUrgentOf(_)
            | Stated::Call(_)
            | Stated::Group(_)
            | Stated::Snapshot(_)
            | Stated::Term(_) => Vec::new(),
        }
    }

    /// The option that names the todos of [`Stated::references`], as a
    /// refusal quotes it.
    pub fn flag(&self) -> &'static str {
        match self {
            Stated::Priority(_) | Stated::Deadline(_) | Stated::As(_) | Stated::MostUrgentOf(_) => {
                "--as"
            }
            Stated::Call(_) => "--arg",
            Stated::Group(_) => "--all-of",
            Stated::Snapshot(_) => "--snapshot-of",
            Stated::Term(_) => "--term",
        }
    }
}

/// One `--arg`, read by the sort of its parameter: a value, a todo that a
/// term argument names, or a todo that an entity argument names.
enum Read {
    Value(Argument<Term>),
    Target(Target),
    Entity(TodoId),
}

impl Read {
    fn into_argument(self) -> Result<Argument<Term>, Error> {
        Ok(match self {
            Read::Value(arg) => arg,
            Read::Target(target) => Argument::Term(target.term()?),
            Read::Entity(id) => Argument::Entity(id.as_str().to_owned()),
        })
    }
}

/// Why `word` names no one body, as a refusal says it, with what to give
/// `instead` (`give --call`, or `write` in a body).
pub fn unresolved(word: &Word, why: Unresolved<'_>, instead: &str) -> String {
    match why {
        Unresolved::Undefined => format!(
            "the store defines no word {word}; define it first with `prodrome define {word} '<a body>'`, or {instead} the hash of a body"
        ),
        Unresolved::Conflict(hashes) => {
            let all: Vec<String> = hashes.iter().map(|hash| hash.to_hex()).collect();
            format!(
                "{word} has {} definitions, which writers wrote without seeing each other: {}; {instead} the hash of the one you mean, or define {word} again",
                hashes.len(),
                all.join(", ")
            )
        }
        Unresolved::Claimed(claims) => {
            let all: Vec<String> = claims
                .iter()
                .map(|(hash, actor)| format!("{actor} claims {hash}"))
                .collect();
            format!(
                "no Defined of {word} binds under this reading, because the policy does not trust its writer: {}; {instead} that hash to call the body anyway",
                all.join(", ")
            )
        }
    }
}

/// Whole days (`3d`) or whole hours (`12h`), with an optional sign, where
/// the span is one that a span field can hold.
fn span(text: &str) -> Option<Delta> {
    let unit = text.chars().last()?;
    let count: i64 = text[..text.len() - unit.len_utf8()].parse().ok()?;
    match unit {
        'd' => Delta::try_days(count),
        'h' => Delta::try_hours(count),
        _ => None,
    }
}

/// The argument `index` of a call, `text`, as the sort `sort` of its
/// parameter reads it. The value is not checked against its sort's range:
/// `mk_call` checks it.
fn argument(
    index: usize,
    sort: Sort,
    text: &str,
    resolve: &mut impl FnMut(&'static str, &str, Named) -> Result<Target, Error>,
) -> Result<Read, Error> {
    let refused = |takes: String| {
        Error::Usage(format!(
            "--arg {text}: argument {index} has the sort {sort}, which takes {takes}"
        ))
    };
    match sort {
        Sort::Term => match words::number(text) {
            Some(value) => mk_flat(value)
                .map(|flat| Read::Value(Argument::Term(flat)))
                .map_err(|why| refused(format!("a number as Flat: {why}"))),
            None => Ok(Read::Target(resolve(
                "--arg",
                text,
                Named::parse("--arg", text)?,
            )?)),
        },
        Sort::Unit | Sort::Real => words::number(text)
            .map(|value| Read::Value(Argument::Number(value)))
            .ok_or_else(|| refused("a number".to_owned())),
        Sort::Instant => fpl::parse_iso(text)
            .map(|at| Read::Value(Argument::At(at)))
            .map_err(|_| refused("an ISO instant, such as 2027-01-04T09:00:00".to_owned())),
        Sort::Span => span(text)
            .map(|span| Read::Value(Argument::Span(span)))
            .ok_or_else(|| {
                refused("whole days, such as 3d, or whole hours, such as 12h".to_owned())
            }),
        Sort::Entity => TodoId::new(text)
            .map(Read::Entity)
            .map_err(|why| refused(format!("a todo id: {why}"))),
    }
}

/// The words, as `add` and `revise` take them. An option whose value is its
/// default is left out.
impl fmt::Display for Stated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Stated::Priority(n) => write!(f, "--priority {}", n.0),
            Stated::Deadline(deadline) => {
                write!(f, "--deadline {}", deadline.day.format("%Y-%m-%d"))?;
                if deadline.start.0 != Price::DEFAULT_START {
                    write!(f, " --start {}", deadline.start.0)?;
                }
                if deadline.end.0 != Price::DEFAULT_END {
                    write!(f, " --end {}", deadline.end.0)?;
                }
                // Equal to the default exactly, or the words name the days.
                if deadline.lead_up_days != Price::DEFAULT_LEAD_UP_DAYS {
                    write!(f, " --lead-up-days {}", deadline.lead_up_days)?;
                }
                Ok(())
            }
            Stated::As(target) => write!(f, "--as {target}"),
            Stated::MostUrgentOf(targets) => {
                let words: Vec<String> = targets
                    .targets()
                    .map(|target| format!("--as {target}"))
                    .collect();
                f.write_str(&words.join(" "))
            }
            Stated::Call(called) => {
                write!(f, "--call {}", called.callee)?;
                for word in &called.words {
                    write!(f, " --arg {word}")?;
                }
                Ok(())
            }
            Stated::Group(group) => {
                let members: Vec<String> = group
                    .edges()
                    .iter()
                    .map(|edge| edge.member.to_string())
                    .collect();
                write!(f, "--all-of {}", members.join(","))?;
                if group.exponent() != ALL_OF {
                    write!(f, " --exponent {}", group.exponent())?;
                }
                Ok(())
            }
            Stated::Snapshot(taken) => write!(f, "--snapshot-of {}", taken.of),
            // The print in single quotes, as a POSIX shell reads one word,
            // with each quote of the print closed, escaped and opened again.
            Stated::Term(term) => write!(
                f,
                "--term '{}'",
                fpl::print_term(term).replace('\'', "'\\''")
            ),
        }
    }
}

/// `YYYY-MM-DD`. A time of day in the argument is refused rather than
/// honoured: `--deadline` takes a day, and admitting two spellings would
/// make the hour of [`DEADLINE_HOUR`] sometimes true.
fn deadline_day(day: &str) -> Result<chrono::NaiveDate, Error> {
    if day.len() != 10 || !day.is_char_boundary(10) {
        return Err(Error::Usage(format!(
            "--deadline takes a day, YYYY-MM-DD, got {day:?}"
        )));
    }
    Ok(fpl::parse_iso(day)?.date())
}

/// An ISO instant off the command line, or the machine's clock.
///
/// THE ONLY READ OF THE CLOCK IN THIS CRATE. The core has none: an event's
/// `at` is data, and folding is a query at an instant the caller names. A host
/// still has to name one when the caller did not, and this is where it does.
pub fn instant(named: Option<&str>) -> Result<Datetime, Error> {
    match named {
        Some(text) => Ok(datetime_of(fpl::parse_iso(text)?)?),
        None => Ok(datetime_of(chrono::Local::now().naive_local())?),
    }
}

/// An instant as the string every boundary in this repository spells it with.
pub fn iso(at: Datetime) -> String {
    fpl::iso(instant_of(at))
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    use prodrome::fpl::{print_term, Closed, Env, Instant};
    use prodrome::term::{CurvePoint, Term};
    use proptest::prelude::*;

    fn fulfillment(term: &Term, now: Instant, env: &Env) -> f64 {
        prodrome::fpl::fulfillment(&Closed::of(term).expect("no Ref"), now, env)
            .expect("a price the command line writes has a value")
    }

    fn price() -> Price {
        Price {
            priority: None,
            deadline: None,
            priced_as: Vec::new(),
            start: 55,
            end: 5,
            lead_up_days: 3.0,
            call: None,
            args: Vec::new(),
            snapshot_of: None,
            term: None,
            all_of: Vec::new(),
            weight: None,
            offset: None,
            exponent: None,
        }
    }

    /// A body with a parameter of each sort, in the order entity, instant,
    /// span, term, unit, real.
    const EVERY_SORT: &str = "Least(terms=(After(event=Arg(index=0, sort='entity'), \
        anchor=Arg(index=1, sort='instant'), term=Shift(delta=Arg(index=2, sort='span'), \
        term=Arg(index=3, sort='term')), pending=Flat(value=Arg(index=4, sort='unit')), \
        needs=None), Offset(delta=Arg(index=5, sort='real'), term=Flat(value=0.5))))";

    fn every_sort() -> prodrome::term::Body {
        fpl::parse_body(EVERY_SORT).expect("a body")
    }

    /// A set of stores whose legacy prodrome holds the body [`EVERY_SORT`].
    static STORES: std::sync::LazyLock<fpl::Stores> = std::sync::LazyLock::new(|| {
        fpl::Stores::new().defining(
            fpl::Prodrome::Legacy,
            prodrome::term::Bodies::new().with(every_sort()),
        )
    });

    /// The words of a store that holds the body [`EVERY_SORT`] and names no
    /// body: a call is written by its hash.
    fn words() -> Words<'static> {
        Words::of(
            &STORES,
            fpl::Prodrome::Legacy,
            prodrome::names::Named::none(),
        )
    }

    /// The target of each value of `--as`, as the command line resolves it
    /// where no directory is opened: a directory names a store whose genesis
    /// is the directory's name, padded to 64 characters with `f`.
    fn resolve(_: &str, _: &str, named: Named) -> Result<Target, Error> {
        Ok(match named {
            Named::Here(id) => Target::Here(id),
            Named::Genesis(genesis, id) => Target::There(genesis, id),
            Named::Dir(dir, id) => {
                let hex: String = dir
                    .to_string_lossy()
                    .bytes()
                    .map(|b| format!("{:x}", b % 16))
                    .chain(std::iter::repeat("f".to_owned()))
                    .take(64)
                    .collect();
                Target::There(Hash::new(hex).expect("64 hex characters"), id)
            }
        })
    }

    /// The snapshot of a todo, which these tests never take: a store is
    /// read for it, in `cli/tests/snapshot.rs`.
    fn take(_: &str, _: Target) -> Result<Taken, Error> {
        Err(Error::usage("no store is read here"))
    }

    fn term_of(price: &Price) -> Result<Option<Term>, Error> {
        Stated::of(price, &words(), None, resolve, take)?
            .map(|stated| stated.term())
            .transpose()
    }

    #[test]
    fn a_priority_is_a_flat_term_at_that_percentage() {
        let term = term_of(&Price {
            priority: Some(70),
            ..price()
        })
        .expect("70 is a priority")
        .expect("a priority is a price");
        assert_eq!(print_term(&term), "Flat(value=0.7)");
    }

    #[test]
    fn low_is_urgent() {
        let env = Env::new();
        let now = fpl::parse_iso("2026-09-10T09:00:00").expect("an instant");
        let urgent = term_of(&Price {
            priority: Some(10),
            ..price()
        })
        .expect("valid")
        .expect("a price");
        let parked = term_of(&Price {
            priority: Some(90),
            ..price()
        })
        .expect("valid")
        .expect("a price");
        assert!(fulfillment(&urgent, now, &env) < fulfillment(&parked, now, &env));
    }

    #[test]
    fn a_deadline_is_a_decay_onto_five_in_the_evening() {
        let term = term_of(&Price {
            deadline: Some("2026-09-15".to_owned()),
            ..price()
        })
        .expect("a day")
        .expect("a deadline is a price");
        assert_eq!(
            print_term(&term),
            "Decay(start=0.55, end=0.05, end_date=datetime(2026, 9, 15, 17, 0, 0), lead_up=timedelta(days=3), start_date=None)"
        );
    }

    #[test]
    fn a_deadline_bites_as_it_approaches() {
        let env = Env::new();
        let term = term_of(&Price {
            deadline: Some("2026-09-15".to_owned()),
            ..price()
        })
        .expect("valid")
        .expect("a price");
        let far = fpl::parse_iso("2026-09-01T09:00:00").expect("an instant");
        let near = fpl::parse_iso("2026-09-15T09:00:00").expect("an instant");
        assert!(fulfillment(&term, near, &env) < fulfillment(&term, far, &env));
    }

    #[test]
    fn neither_flag_is_no_price_and_not_a_zero() {
        assert!(term_of(&price()).expect("no price is allowed").is_none());
    }

    #[test]
    fn a_percentage_above_a_hundred_is_refused() {
        assert!(term_of(&Price {
            priority: Some(101),
            ..price()
        })
        .is_err());
    }

    #[test]
    fn a_deadline_with_a_time_of_day_is_refused() {
        assert!(term_of(&Price {
            deadline: Some("2026-09-15T09:00:00".to_owned()),
            ..price()
        })
        .is_err());
    }

    fn priced_as(ids: &[&str]) -> Price {
        Price {
            priced_as: ids.iter().map(|id| (*id).to_owned()).collect(),
            ..price()
        }
    }

    /// One `--as` writes the reference itself, and not a `Least` of one.
    #[test]
    fn one_as_is_the_reference_itself() {
        let term = term_of(&priced_as(&["predict-1"]))
            .expect("an id")
            .expect("a price");
        assert_eq!(print_term(&term), "Ref(todo='predict-1')");
    }

    /// Several `--as` write a `Least` of their references, sorted by id, so
    /// the order of the words changes no byte.
    #[test]
    fn several_as_are_the_least_of_their_references_in_the_order_of_their_ids() {
        let term = term_of(&priced_as(&["predict-2", "predict-1"]))
            .expect("ids")
            .expect("a price");
        assert_eq!(
            print_term(&term),
            "Least(terms=(Ref(todo='predict-1'), Ref(todo='predict-2')))"
        );
    }

    #[test]
    fn a_todo_named_twice_is_refused() {
        let refusal = term_of(&priced_as(&["a", "b", "a"])).expect_err("a duplicate");
        assert_eq!(
            refusal.to_string(),
            "--as a is given twice, and the second changes nothing; give --as a once"
        );
    }

    const G: &str = "5e0c9b1d07a4f2c86e3b9d10a5c7e2f4b8d6013c9e7a5f2d4b1c8e6a3f0d9b72";

    /// A value of `--as` splits at its last `/`: a genesis of 64 lowercase
    /// hex characters, any other text a directory, and the todo after it.
    #[test]
    fn a_value_of_as_names_a_todo_of_this_store_a_genesis_or_a_directory() {
        let id = |text: &str| TodoId::new(text).expect("an id");
        let genesis = Hash::new(G).expect("a genesis");
        assert_eq!(
            Named::parse("--as", "claim-9").expect("parses"),
            Named::Here(id("claim-9"))
        );
        assert_eq!(
            Named::parse("--as", &format!("{G}/claim-9")).expect("parses"),
            Named::Genesis(genesis, id("claim-9"))
        );
        for dir in ["../claims", "5e0c9b1d", "./".to_owned().as_str(), "a/b/c"] {
            assert_eq!(
                Named::parse("--as", &format!("{dir}/claim-9")).expect("parses"),
                Named::Dir(PathBuf::from(dir), id("claim-9")),
                "{dir}"
            );
        }
        let upper = G.to_uppercase();
        assert_eq!(
            Named::parse("--as", &format!("{upper}/claim-9")).expect("parses"),
            Named::Dir(PathBuf::from(upper), id("claim-9")),
            "upper case is no genesis"
        );
        assert_eq!(
            Named::parse("--as", "/claim-9").expect("parses"),
            Named::Dir(PathBuf::from("/"), id("claim-9"))
        );
        assert_eq!(
            term_of(&priced_as(&["../claims/Claim 9"]))
                .expect_err("no id")
                .to_string(),
            "--as ../claims/Claim 9: todo id must match ^[a-z0-9_-]+$ (nonempty), got \"Claim 9\""
        );
        assert!(term_of(&priced_as(&["Not-An-Id"])).is_err());
    }

    /// A todo of another store writes `RefIn` with the whole genesis, and
    /// sorts after every todo of this store, by genesis and then by id. Two
    /// forms that name one todo are a todo named twice.
    #[test]
    fn a_todo_of_another_store_is_a_qualified_reference_sorted_after_this_store() {
        let term = term_of(&priced_as(&[&format!("{G}/claim-9")]))
            .expect("a genesis")
            .expect("a price");
        assert_eq!(
            print_term(&term),
            format!("RefIn(store='{G}', entity='claim-9')")
        );
        let term = term_of(&priced_as(&[&format!("{G}/claim-9"), "predict-1"]))
            .expect("two")
            .expect("a price");
        assert_eq!(
            print_term(&term),
            format!("Least(terms=(Ref(todo='predict-1'), RefIn(store='{G}', entity='claim-9')))")
        );
        let refusal = term_of(&priced_as(&[
            &format!("{G}/claim-9"),
            &format!("{G}/claim-9"),
        ]))
        .expect_err("twice");
        assert_eq!(
            refusal.to_string(),
            format!("--as {G}/claim-9 is given twice, and the second changes nothing; give --as {G}/claim-9 once")
        );
    }

    /// A term that no words write has no words: a `Least` out of order, a
    /// `Least` of one, and a qualified reference whose store is a declared
    /// name and not a genesis. A term with no reference and no call that no
    /// shorter words write, such as a number that is no whole percentage,
    /// has the words `--term`, which write it again.
    #[test]
    fn a_term_that_no_words_write_has_no_words() {
        for term in [mk_flat(0.705).expect("a value"), fpl::mk_absent()] {
            let stated = Stated::of_term(&term, &words()).expect("words");
            assert_eq!(
                stated.to_string(),
                format!("--term '{}'", print_term(&term))
            );
            let Stated::Term(again) = Stated::literal(&print_term(&term)).expect("a term") else {
                panic!("--term writes a term")
            };
            assert_eq!(again, term);
        }
        let unsorted = mk_least(vec![
            mk_ref("b".to_owned()).expect("an id"),
            mk_ref("a".to_owned()).expect("an id"),
        ])
        .expect("two members");
        let there_first = mk_least(vec![
            mk_ref_in(G.to_owned(), "a".to_owned()).expect("a reference"),
            mk_ref("b".to_owned()).expect("an id"),
        ])
        .expect("two members");
        let one = mk_least(vec![mk_ref("a".to_owned()).expect("an id")]).expect("a member");
        let qualified = fpl::mk_ref_in("g".to_owned(), "a".to_owned()).expect("a reference");
        for term in [unsorted, there_first, one, qualified] {
            assert_eq!(
                Stated::of_term(&term, &words()),
                None,
                "{}",
                print_term(&term)
            );
        }
    }

    /// A call with an argument of each sort writes one call, and its words
    /// name the hash where no word names the body, with each argument as
    /// `--arg` reads it.
    #[test]
    fn a_call_reads_each_argument_by_its_sort() {
        let hash = every_sort().hash().to_hex();
        let call = Price {
            call: Some(hash.clone()),
            args: ["ada-1", "2027-01-04T09:00:00", "-2d", "0.25", "0.5", "-0.5"]
                .map(str::to_owned)
                .to_vec(),
            ..price()
        };
        let term = term_of(&call).expect("fits").expect("a price");
        assert_eq!(
            print_term(&term),
            format!(
                "Call(definition='{hash}', args=('ada-1', datetime(2027, 1, 4, 9, 0, 0), timedelta(days=-2), Flat(value=0.25), 0.5, -0.5))"
            )
        );
        assert_eq!(
            Stated::of_term(&term, &words()).expect("words").to_string(),
            format!(
                "--call {hash} --arg ada-1 --arg 2027-01-04T09:00:00 --arg -2d --arg 0.25 --arg 0.5 --arg -0.5"
            )
        );
        let refused = |args: [&str; 6]| {
            term_of(&Price {
                args: args.map(str::to_owned).to_vec(),
                ..call.clone()
            })
            .expect_err("refused")
            .to_string()
        };
        assert_eq!(
            refused(["Ada", "2027-01-04", "1d", "0.5", "0.5", "0.5"]),
            "--arg Ada: argument 0 has the sort entity, which takes a todo id: todo id must match ^[a-z0-9_-]+$ (nonempty), got \"Ada\""
        );
        assert_eq!(
            refused(["a", "soon", "1d", "0.5", "0.5", "0.5"]),
            "--arg soon: argument 1 has the sort instant, which takes an ISO instant, such as 2027-01-04T09:00:00"
        );
        assert_eq!(
            refused(["a", "2027-01-04", "90m", "0.5", "0.5", "0.5"]),
            "--arg 90m: argument 2 has the sort span, which takes whole days, such as 3d, or whole hours, such as 12h"
        );
        assert_eq!(
            refused(["a", "2027-01-04", "1d", "0.5", "1.5", "0.5"]),
            format!("--call {hash}: nothing was written: the call does not fit definition {hash}: argument 4: a unit must be in [0, 1], got 1.5")
        );
    }

    /// The two spans that a reader of `--arg` once read by panicking: a text
    /// whose last character is more than one byte, and a count of days that
    /// no span holds. Each is refused in the words of the table.
    #[test]
    fn a_span_that_is_no_span_is_refused_and_does_not_panic() {
        for text in [
            "é",
            "1é",
            "106751991168d",
            "-106751991168d",
            "9223372036854775807h",
            "d",
            "",
        ] {
            let refusal = argument(2, Sort::Span, text, &mut resolve)
                .err()
                .unwrap_or_else(|| panic!("{text:?} is no span"));
            assert_eq!(
                refusal.to_string(),
                format!("--arg {text}: argument 2 has the sort span, which takes whole days, such as 3d, or whole hours, such as 12h")
            );
        }
    }

    /// A todo whose id reads as a number is given to a term parameter as
    /// `todo:ID`, and the words of such a call print that form, so that they
    /// write the call again.
    #[test]
    fn a_todo_whose_id_is_digits_is_given_as_todo_colon() {
        let body = fpl::parse_body("Arg(index=0, sort='term')").expect("a body");
        let stores = fpl::Stores::new().defining(
            fpl::Prodrome::Legacy,
            prodrome::term::Bodies::new().with(body.clone()),
        );
        let words = Words::of(
            &stores,
            fpl::Prodrome::Legacy,
            prodrome::names::Named::none(),
        );
        let call = |arg: &str| {
            Stated::of(
                &Price {
                    call: Some(body.hash().to_hex()),
                    args: vec![arg.to_owned()],
                    ..price()
                },
                &words,
                None,
                resolve,
                take,
            )
            .expect("a call")
            .expect("a price")
            .term()
            .expect("a term")
        };
        assert_eq!(
            print_term(&call("todo:1")),
            format!("Call(definition='{}', args=(Ref(todo='1'),))", body.hash())
        );
        assert_eq!(
            print_term(&call("1")),
            format!(
                "Call(definition='{}', args=(Flat(value=1.0),))",
                body.hash()
            )
        );
        let stated = Stated::of_term(&call("todo:1"), &words).expect("words");
        assert_eq!(
            stated.to_string(),
            format!("--call {} --arg todo:1", body.hash())
        );
    }

    /// A value of the group, as clap would hand it over: one form, with any
    /// value that its option takes. A value of `--as` is a todo of this
    /// store, a todo of a store named by its genesis, or a todo of a store
    /// named by its directory.
    fn a_price() -> impl Strategy<Value = Price> {
        let id = prop_oneof![
            "[a-d][a-d0-9_-]{0,3}",
            ("[0-9a-f]{64}", "[a-d][a-d0-9_-]{0,3}").prop_map(|(g, id)| format!("{g}/{id}")),
            "[a-d][a-d0-9_-]{0,3}".prop_map(|id| format!("{G}/{id}")),
            ("(\\.\\./)?[a-z]{1,6}", "[a-d][a-d0-9_-]{0,3}")
                .prop_map(|(dir, id)| format!("{dir}/{id}")),
        ];
        prop_oneof![
            any::<u8>().prop_map(|n| Price {
                priority: Some(n),
                ..price()
            }),
            (
                (2000_i32..2100, 1_u32..13, 1_u32..29),
                any::<u8>(),
                any::<u8>(),
                prop_oneof![
                    Just(3.0),
                    (1_u32..60).prop_map(f64::from),
                    0.001_f64..400.0,
                    (1_u32..10_000).prop_map(|n| f64::from(n) / 8.0),
                ],
            )
                .prop_map(|((year, month, day), start, end, lead_up_days)| Price {
                    deadline: Some(format!("{year:04}-{month:02}-{day:02}")),
                    start,
                    end,
                    lead_up_days,
                    ..price()
                }),
            prop::collection::vec(id.clone(), 1..5).prop_map(|ids| Price {
                priced_as: ids,
                ..price()
            }),
            (
                "[a-d][a-d0-9_-]{0,3}",
                ((1_i32..9999), 1_u32..13, 1_u32..29, 0_u32..24, 0_u32..60),
                (-400_i64..400, prop_oneof![Just("d"), Just("h")]),
                prop_oneof![
                    (0_u32..=100).prop_map(|n| format!("{}", f64::from(n) / 100.0)),
                    id,
                    "todo:[0-9]{1,3}",
                ],
                prop_oneof![
                    (0_u32..=1000).prop_map(|n| f64::from(n) / 1000.0),
                    0.0_f64..=1.0
                ],
                -1.0_f64..=1.0,
            )
                .prop_map(
                    |(
                        entity,
                        (year, month, day, hour, minute),
                        (count, unit),
                        term,
                        unit_value,
                        real,
                    )| Price {
                        call: Some(every_sort().hash().to_hex()),
                        args: vec![
                            entity,
                            format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:00"),
                            format!("{count}{unit}"),
                            term,
                            format!("{unit_value:?}"),
                            format!("{real:?}"),
                        ],
                        ..price()
                    }
                ),
            // `--all-of`, with an exponent in the range, at the ends of the
            // range, and now and then outside it, which the command refuses.
            (
                prop::collection::btree_set("[a-d][a-d0-9_-]{0,3}", 1..5),
                prop_oneof![
                    Just(None),
                    Just(Some(ALL_OF)),
                    Just(Some(0.0)),
                    Just(Some(-32.0)),
                    (-32.0_f64..=0.0).prop_map(Some),
                    (-40.0_f64..8.0).prop_map(Some),
                ],
            )
                .prop_map(|(members, exponent)| Price {
                    all_of: members.into_iter().collect(),
                    exponent,
                    ..price()
                }),
            // `--term`, with a number that is no whole percentage, or a
            // curve whose label holds quotes and spaces, so that the words
            // quote a print that holds a single quote.
            prop_oneof![
                (0.0_f64..=1.0).prop_map(|value| format!("Flat(value={value:?})")),
                ("[a-z' \"]{0,6}", 0.0_f64..=1.0).prop_map(|(label, value)| {
                    let point = CurvePoint {
                        at: fpl::parse_iso("2027-01-04T09:00:00").expect("an instant"),
                        value,
                        label,
                    };
                    print_term(&fpl::mk_curve(vec![point]).expect("one point"))
                }),
            ]
            .prop_map(|text| Price {
                term: Some(text),
                ..price()
            }),
        ]
    }

    /// The words of a price as a POSIX shell splits them: a space between
    /// two words, a single quote around a word that holds spaces, and a
    /// backslash before a quote outside the quotes, as [`Stated`]'s
    /// `Display` writes them.
    fn shell_words(text: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut word = String::new();
        let mut quoted = false;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            match (quoted, c) {
                (false, ' ') => words.push(std::mem::take(&mut word)),
                (false, '\\') => word.extend(chars.next()),
                (_, '\'') => quoted = !quoted,
                (_, c) => word.push(c),
            }
        }
        words.push(word);
        words
    }

    /// The group `price` alone, as `add` and `revise` parse it.
    #[derive(clap::Parser)]
    struct Group {
        #[command(flatten)]
        price: Price,
    }

    proptest! {
        #![proptest_config(crate::cases::cases(256))]

        /// No text makes the reader of an argument panic, whatever the sort
        /// of its parameter, and every refusal names the argument.
        #[test]
        fn no_text_makes_the_reader_of_an_argument_panic(
            text in prop_oneof![any::<String>(), "[0-9a-z:/.+-]{0,24}[dh]?"],
            sort in prop::sample::select(Sort::ALL.to_vec()),
        ) {
            if let Err(refusal) = argument(0, sort, &text, &mut resolve) {
                prop_assert!(
                    refusal.to_string().starts_with(&format!("--arg {text}")),
                    "{}",
                    refusal
                );
            }
        }

        /// The round trip of the words, for every value of the group that
        /// the command line accepts, `--as STORE/TODO` in its directory form
        /// and its genesis form included, and `--call` with an argument of
        /// each sort: the words of the term that it writes write the same
        /// term again, with the same print. The words of a todo of another
        /// store are its genesis form.
        #[test]
        fn the_words_write_the_term_that_they_state(price in a_price()) {
            let Ok(Some(stated)) = Stated::of(&price, &words(), None, resolve, take) else {
                // A refused value writes nothing, so it has no words.
                return Ok(());
            };
            let Ok(term) = stated.term() else {
                // A value that the term's constructor refuses, such as a
                // `--start` above 98, writes nothing either.
                return Ok(());
            };
            // `of_term` gives no words to a group: `show` gives its rule.
            // The words of a group are those of the `Display` of its form.
            let said = match stated {
                Stated::Group(_) => stated.to_string(),
                Stated::Priority(_)
                | Stated::Deadline(_)
                | Stated::As(_)
                | Stated::MostUrgentOf(_)
                | Stated::Call(_)
                | Stated::Snapshot(_)
                | Stated::Term(_) => Stated::of_term(&term, &words())
                    .expect("a term the command line writes has words")
                    .to_string(),
            };
            let mut argv = vec!["words".to_owned()];
            argv.extend(shell_words(&said));
            let parsed = Group::try_parse_from(argv).expect("the words parse");
            let again = Stated::of(&parsed.price, &words(), None, resolve, take)
                .expect("the words are admitted")
                .expect("the words state a price")
                .term()
                .expect("the words write a term");
            prop_assert_eq!(print_term(&again), print_term(&term), "{}", said);
            prop_assert_eq!(again, term);
        }
    }

    #[test]
    fn an_instant_is_a_day_or_a_moment() {
        assert_eq!(
            iso(instant(Some("2026-09-09")).expect("a day")),
            "2026-09-09T00:00:00"
        );
        assert_eq!(
            iso(instant(Some("2026-09-09T17:30:00")).expect("a moment")),
            "2026-09-09T17:30:00"
        );
        assert!(instant(Some("yesterday")).is_err());
    }
}
