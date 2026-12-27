//! The exchange of two holders of one store (SPEC §3, "An exchange"): each
//! tells the other what it holds, and sends the objects that the other
//! lacks.
//!
//! A store is a set of objects, and the exchange is the union of two sets.
//! A letter only ever adds objects, so the letters can be lost, repeated and
//! reordered. Each letter states whether its writer begins with it, or
//! answers one of the reader. A holder always answers a letter that begins,
//! whatever it sent before. It does not repeat an answer to answers, so the
//! letters end.
//!
//! A report also states its [`Place`] in the history of its writer, and the
//! newest letter of the reader that its writer had heard: one number for each
//! run in a letter that begins, and one place in an answer. So a reader knows
//! which of two reports of one run was said later, whatever the order in which
//! they arrive. It knows which of two runs is the later one only where one of
//! them had heard a letter that the reader sent after it heard the other.
//! Otherwise it keeps what both said.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use crate::dag::{read_canonical, Dag, Reach};
use crate::sign::Secret;
use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Literal, Record};
use prodrome_data::literal::{print_literal, ProdromeError, Table};
use prodrome_data::schema::Schema;
use prodrome_data::sign::{PublicKey, Said, Signature, Unsigned};

/// One letter of a run.
///
/// It is the letter number `at` that the run `run` of a holder sent to one
/// other holder.
///
/// A *run* is one life of a program, from its start until it ends or loses
/// its store. A run only gains objects, so what one of its reports states
/// stays true of it. A program that drops an object from its store is a new
/// run from then on. Later letters of a run have higher numbers. Two runs of
/// one holder have two names, and their names say nothing of which came first:
/// a run that lost all that it had cannot know that there was one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Literal)]
#[literal(crate = prodrome_data)]
pub struct Place {
    pub run: Hash,
    pub at: u64,
}

/// What a run states that it holds at one place of its history: each name in
/// `both` or `more`, and everything that these names rest on. The constructor
/// states what caused the letter.
///
/// `heard` states the newest letter that the writer has heard of the reader:
/// the number of one for each run that a letter that begins is for, and the
/// one place that an answer answers. `both` has the names that the writer
/// knows each of these runs to hold also. It is empty where the writer has no
/// report. `more` has the other names.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Report {
    /// The writer sent the letter for a reason of its own: its transport
    /// connected, it wrote, or its clock ran. The reader always answers it,
    /// also with a letter that it sent before.
    Begin {
        place: Place,
        heard: BTreeMap<Hash, u64>,
        both: BTreeSet<Hash>,
        more: BTreeSet<Hash>,
    },
    /// The writer sent the letter because one of the reader arrived. A run of
    /// the reader that `heard` does not name can read it also.
    Answer {
        place: Place,
        heard: Place,
        both: BTreeSet<Hash>,
        more: BTreeSet<Hash>,
    },
}

impl Report {
    /// The place of this report in the history of its writer.
    #[must_use]
    pub fn place(&self) -> Place {
        let (Report::Begin { place, .. } | Report::Answer { place, .. }) = self;
        *place
    }

    /// The number of the newest letter of `run`, a run of the reader, that
    /// the writer had heard when it wrote this report. It is 0 where the
    /// writer had heard none.
    fn heard(&self, run: Hash) -> u64 {
        let of_run = match self {
            Report::Begin { heard, .. } => heard.get(&run).copied(),
            Report::Answer { heard, .. } => (heard.run == run).then_some(heard.at),
        };
        of_run.unwrap_or(0)
    }

    fn both(&self) -> &BTreeSet<Hash> {
        let (Report::Begin { both, .. } | Report::Answer { both, .. }) = self;
        both
    }

    /// Every name that the report states.
    fn names(&self) -> impl Iterator<Item = &Hash> {
        let (Report::Begin { both, more, .. } | Report::Answer { both, more, .. }) = self;
        both.iter().chain(more)
    }
}

/// A report that only [`SignedReport::open`] gives, because anyone who can
/// send a letter can write a report.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub struct SignedReport {
    report: Report,
    key: PublicKey,
    signature: Signature,
}

impl SignedReport {
    /// The report, and the key that signed it for `reader`. A caller gives
    /// the report to the [`Peer`] of that key's holder, and to no other.
    ///
    /// # Errors
    ///
    /// The signature is not one by the stated key of this report for
    /// `reader`.
    pub fn open(self, reader: &PublicKey) -> Result<(PublicKey, Report), ProdromeError> {
        let print = print_literal(&self.report.to_value());
        let said = Said::Report {
            reader,
            print: &print,
        };
        if self.key.verifies_said(&said, &self.signature) {
            Ok((self.key, self.report))
        } else {
            Err(ProdromeError::invalid(format!(
                "{} did not sign this report for {reader}",
                self.key
            )))
        }
    }
}

/// What a holder sends: a report and the prints of objects.
/// `R` is [`Report`], or [`SignedReport`] where another program can write
/// to the reader.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub struct Letter<R = Report> {
    pub report: R,
    /// The prints, each after the objects that it rests on.
    /// [`Dag::from_texts`] reads them.
    pub prints: Vec<String>,
}

impl Letter {
    /// This letter with its report signed by `secret`, for the holder of
    /// `reader`. The prints need no signature of the letter: an object that
    /// is signed has its own.
    #[must_use]
    pub fn sign(self, secret: &Secret, reader: &PublicKey) -> Letter<SignedReport> {
        let signature = secret.sign_report(reader, &print_literal(&self.report.to_value()));
        self.signed(secret.public(), signature)
    }

    /// The print of this letter signed by `key` for the holder of `reader`,
    /// without the signature, for a key that another program holds. With the
    /// signature that RFC 8032 gives, it is the print of what [`Letter::sign`]
    /// gives (law 286).
    #[must_use]
    pub fn unsigned(self, key: PublicKey, reader: &PublicKey) -> Unsigned {
        let report = print_literal(&self.report.to_value());
        Unsigned::report(reader, &report, |signature| {
            self.clone().signed(key.clone(), signature).print()
        })
    }

    fn signed(self, key: PublicKey, signature: Signature) -> Letter<SignedReport> {
        Letter {
            report: SignedReport {
                report: self.report,
                key,
                signature,
            },
            prints: self.prints,
        }
    }
}

/// The constructors of a letter's print.
const LETTER: Table = Table(&[
    <Letter<Report> as Record>::CONSTRUCTOR,
    Report::CONSTRUCTORS[0],
    Report::CONSTRUCTORS[1],
    Place::CONSTRUCTOR,
    SignedReport::CONSTRUCTOR,
]);

impl<R: Literal> Letter<R> {
    /// The canonical print of the letter.
    #[must_use]
    pub fn print(&self) -> String {
        print_literal(&self.to_value())
    }

    /// Reads the text that [`Letter::print`] writes.
    ///
    /// # Errors
    ///
    /// The text is not the canonical print of a letter with a report `R`.
    pub fn parse(text: &str) -> Result<Letter<R>, ProdromeError> {
        read_canonical(text, &LETTER, "a letter is not in its canonical print")
    }
}

/// What one holder knows of another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// The last letter that this holder sent. Its number is 0 before the
    /// first one.
    place: Place,
    /// What each run of the other holder reported.
    heard: BTreeMap<Hash, Heard>,
    /// Every name that a report stated, to this program or to one that gave
    /// it the name.
    reached: BTreeSet<Hash>,
}

/// What the letters of one run of the other holder stated, together. A run
/// only gains objects, so the numbers and the names are joins: the letters can
/// arrive in any order and more than once.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Heard {
    /// The number of its newest letter that arrived.
    at: u64,
    /// The last letter that this holder had sent when that one arrived.
    after: u64,
    /// The newest letter of this run of this holder that it had heard.
    mine: u64,
    /// The names that it knows this run of this holder to hold also. What it
    /// said before it heard this run was about an earlier one.
    both: BTreeSet<Hash>,
    /// Every name that it stated.
    names: BTreeSet<Hash>,
    then: Then,
}

/// What this holder sent after it heard the run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum Then {
    /// No answer yet to an answer: it sends one where it owes one.
    #[default]
    Nothing,
    /// No answer yet to a letter that began: it sends one, owed or not.
    Asked,
    /// It began, and has heard nothing since.
    Began,
    /// The two lists of its last answer.
    Answered {
        both: BTreeSet<Hash>,
        more: BTreeSet<Hash>,
    },
}

impl Peer {
    /// A holder that has sent no report since this program started.
    ///
    /// `run` is a name that no earlier run of this holder had:
    /// [`Hash::of_digest`] of 32 random bytes, for example. `reached` holds
    /// names that [`Peer::names`] gave before, or none.
    #[must_use]
    pub fn new(run: Hash, reached: impl IntoIterator<Item = Hash>) -> Peer {
        Peer {
            place: Place { run, at: 0 },
            heard: BTreeMap::new(),
            reached: reached.into_iter().collect(),
        }
    }

    /// The runs that a letter that begins goes to, with their names. A run is
    /// left out once another one has heard a letter that this holder sent
    /// after the newest letter of the first arrived: the second was then alive
    /// after what the first one said. A run that was left out and still lives
    /// is in again with its next letter.
    fn runs(&self) -> impl Iterator<Item = (&Hash, &Heard)> {
        let newest = self.heard.values().map(|one| one.mine).max();
        let live = move |one: &Heard| newest <= Some(one.after.max(one.mine));
        self.heard.iter().filter(move |(_, one)| live(one))
    }

    /// Whether this holder, whose objects are `mine`, owes the other a
    /// letter: the other has not reported all that a letter can tell. A caller
    /// whose clock runs asks this, and sends [`Peer::begin`] where it is so.
    ///
    /// A holder of no object that has heard nothing owes a letter also, so
    /// that a program that starts with an empty store asks for the objects.
    ///
    /// # Errors
    ///
    /// The errors of [`Dag::linearise`].
    pub fn owes<E: Schema>(&self, mine: &Dag<E>) -> Result<bool, ProdromeError> {
        for (_, run) in self.runs() {
            if !answered(mine, run)? {
                return Ok(true);
            }
        }
        Ok(self.heard.is_empty())
    }

    /// The letter that begins an exchange, owed or not. A caller sends it
    /// when its transport connects, when it wrote, and when its clock runs
    /// and it [owes](Peer::owes) a letter. The other holder answers it once,
    /// also where it owes nothing or sent the same answer before.
    ///
    /// `print_of` gives the stored print of an object, as a store's `kept`
    /// and [`Dag::print`] do. The letter carries prints of up to `limit`
    /// bytes in total, and at least one where the other lacks an object. The
    /// other's next report asks for the rest. `limit` does not count the
    /// report, which has a name of 64 characters for each tip of `mine`. A
    /// caller can remove prints from the letter, and the report stays true.
    ///
    /// # Errors
    ///
    /// The errors of [`Dag::linearise`], and an object of the letter for
    /// which `print_of` gives no text.
    pub fn begin<E: Schema>(
        &mut self,
        mine: &Dag<E>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Letter, ProdromeError> {
        let runs: Vec<_> = self.runs().map(|(_, run)| &run.names).collect();
        let mut runs = runs.into_iter();
        // Before a report is heard, the names of an earlier program say what
        // to send, and no name is in `both`.
        let lists = match runs.next() {
            None => {
                let lack = mine.lack(&self.reached)?;
                lists(mine, &mine.reach()?, &lack.objects, print_of, limit)?
            }
            Some(first) => {
                let mut known = under(mine, first)?;
                for names in runs {
                    known = known.meet(&under(mine, names)?);
                }
                let lack = mine.lack(&known.tips())?;
                lists(mine, &known, &lack.objects, print_of, limit)?
            }
        };
        let heard = self.runs().map(|(&run, one)| (run, one.at)).collect();
        for run in self.heard.values_mut() {
            run.then = Then::Began;
        }
        let place = self.pass();
        Ok(Letter {
            report: Report::Begin {
                place,
                heard,
                both: lists.both,
                more: lists.more,
            },
            prints: lists.prints,
        })
    }

    /// The answer to the letters of `to`, a run of the other holder, or none
    /// where this holder heard nothing of it since it began. A letter that
    /// begins is always answered once: its writer then knows what this holder
    /// has, and stops owing. After an answer there is none where this holder
    /// owes that run nothing, or where its answer would be equal to its last
    /// one. A caller asks after each letter that it hears, with the run of the
    /// report's [`Place`], and sends what this gives.
    ///
    /// Two holders that each refuse an object of the other owe each other a
    /// letter always. Their answers end, because in one exchange a holder sends
    /// no answer to a run whose two lists, `both` and `more`, are those of its
    /// last answer to that run (SPEC §3, "An exchange"). `print_of` and `limit`
    /// are those of [`Peer::begin`].
    ///
    /// # Errors
    ///
    /// The errors of [`Peer::begin`].
    pub fn answer<E: Schema>(
        &mut self,
        to: Hash,
        mine: &Dag<E>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Option<Letter>, ProdromeError> {
        let Some(run) = self.heard.get_mut(&to) else {
            return Ok(None);
        };
        let silent = match run.then {
            Then::Began => true,
            Then::Asked => false,
            Then::Nothing | Then::Answered { .. } => answered(mine, run)?,
        };
        if silent {
            return Ok(None);
        }
        let known = under(mine, &run.names)?;
        let lack = mine.lack(&run.names)?;
        let Lists { both, more, prints } = lists(mine, &known, &lack.objects, print_of, limit)?;
        let said = Then::Answered {
            both: both.clone(),
            more: more.clone(),
        };
        if run.then == said {
            return Ok(None);
        }
        run.then = said;
        let heard = Place {
            run: to,
            at: run.at,
        };
        let place = self.pass();
        Ok(Some(Letter {
            report: Report::Answer {
                place,
                heard,
                both,
                more,
            },
            prints,
        }))
    }

    /// Passes one place, and gives it: each letter that this holder sends from
    /// now on has a later one. [`Peer::begin`] and [`Peer::answer`] do this
    /// themselves. A caller that computes its letters on a copy of the peer
    /// does it at each change of its state, and makes at most one letter from
    /// each state, so that no two different letters have one place.
    pub fn pass(&mut self) -> Place {
        self.place.at += 1;
        self.place
    }

    /// Takes a report of the other holder, and adds its names to
    /// [`Peer::names`].
    ///
    /// The reports of one run add up, so they can arrive in any order and
    /// more than once. A report of another run stands beside them, because
    /// its arrival does not show which run is the later one. The next letter
    /// that begins goes to both, and an answer to it shows which one lives.
    pub fn hear(&mut self, report: Report) {
        self.reached.extend(report.names());
        let Place { run, at } = report.place();
        let mine = report.heard(self.place.run);
        let one = self.heard.entry(run).or_default();
        one.then = match (&report, mem::take(&mut one.then)) {
            (Report::Begin { .. }, _) => Then::Asked,
            (Report::Answer { .. }, Then::Began) => Then::Nothing,
            (Report::Answer { .. }, then) => then,
        };
        if at > one.at {
            (one.at, one.after) = (at, self.place.at);
        }
        one.mine = one.mine.max(mine);
        one.names.extend(report.names());
        if mine > 0 {
            one.both.extend(report.both());
        }
    }

    /// Every name given to [`Peer::new`] or `extend`, or stated by a report
    /// that was heard. A program that keeps them passes them to [`Peer::new`]
    /// when it starts again.
    #[must_use]
    pub fn names(&self) -> &BTreeSet<Hash> {
        &self.reached
    }

    /// The objects of `mine` that the other holder has ever reported. An
    /// object never leaves this set while `mine` holds it, although the
    /// other can lose its store.
    ///
    /// # Errors
    ///
    /// The errors of [`Dag::linearise`].
    pub fn reached<'d, E: Schema>(&self, mine: &'d Dag<E>) -> Result<Reach<'d>, ProdromeError> {
        under(mine, &self.reached)
    }
}

/// Adds names that [`Peer::names`] gave in another program of this holder.
/// What was heard and answered stays.
impl Extend<Hash> for Peer {
    fn extend<I: IntoIterator<Item = Hash>>(&mut self, reached: I) {
        self.reached.extend(reached);
    }
}

/// The objects of `mine` that are in `names` or beneath one of them.
fn under<'d, 'n, E: Schema>(
    mine: &'d Dag<E>,
    names: impl IntoIterator<Item = &'n Hash>,
) -> Result<Reach<'d>, ProdromeError> {
    let mut reach = mine.reach()?;
    reach.close(names);
    Ok(reach)
}

/// Whether the letters of `run` show that it knows all that a letter can
/// tell: that this holder has each object that the run calls common, that
/// both have each object that the run states and this holder has, and that
/// both have the whole of what this holder can send. A run that names objects
/// and calls none common knows of nothing that both have. It can have left
/// out objects that an earlier run saw reported, and a holder that lost its
/// store since then must say so.
fn answered<E: Schema>(mine: &Dag<E>, run: &Heard) -> Result<bool, ProdromeError> {
    let Heard { both, names, .. } = run;
    let common = under(mine, both)?;
    let known = under(mine, names)?;
    let sendable = mine.lack(names)?.hold;
    let first = both.is_empty() && !names.is_empty();
    Ok(!first
        && both.iter().all(|name| common.contains(name))
        && sendable.iter().all(|name| common.contains(name))
        && known.len() == common.len())
}

/// What a letter states and carries.
struct Lists {
    both: BTreeSet<Hash>,
    more: BTreeSet<Hash>,
    prints: Vec<String>,
}

/// The lists of a letter to a holder that holds `known` of `mine`, and lacks
/// `objects`.
fn lists<E: Schema>(
    mine: &Dag<E>,
    known: &Reach<'_>,
    objects: &[&Hash],
    print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
    limit: usize,
) -> Result<Lists, ProdromeError> {
    let (sent, prints) = batch(objects, print_of, limit)?;
    let both = known.tips();
    let more = &(&mine.tips() | &under(mine, sent)?.tips()) - &both;
    Ok(Lists { both, more, prints })
}

/// The first of `objects` whose prints fit in `limit` bytes, and at least
/// one, with the prints.
fn batch<'d>(
    objects: &[&'d Hash],
    print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
    limit: usize,
) -> Result<(Vec<&'d Hash>, Vec<String>), ProdromeError> {
    let (mut sent, mut prints, mut bytes) = (Vec::new(), Vec::new(), 0_usize);
    for &name in objects {
        let print = print_of(name)
            .and_then(|print| String::from_utf8(print).ok())
            .ok_or_else(|| ProdromeError::invalid(format!("object {name} has no print to send")))?;
        bytes = bytes.saturating_add(print.len());
        if bytes > limit && !sent.is_empty() {
            break;
        }
        sent.push(name);
        prints.push(print);
    }
    Ok((sent, prints))
}
