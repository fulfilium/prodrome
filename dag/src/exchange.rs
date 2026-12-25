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

use std::collections::BTreeSet;
use std::mem;

use crate::dag::{read_canonical, Dag, Reach};
use crate::sign::Secret;
use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Literal, Record};
use prodrome_data::literal::{print_literal, ProdromeError, Table};
use prodrome_data::schema::Schema;
use prodrome_data::sign::{PublicKey, Said, Signature};

/// What a holder states that it holds: each name in `both` or `more`, and
/// everything that these names rest on. The constructor states what caused
/// the letter.
///
/// `both` has the names that the writer knows the reader to hold also, by
/// what the reader reported. It is empty where the writer has no report.
/// `more` has the other names.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub enum Report {
    /// The writer sent the letter for a reason of its own: its transport
    /// connected, it wrote, or its clock ran. The reader always answers it,
    /// from this report alone, also with a letter that it sent before.
    Begin {
        both: BTreeSet<Hash>,
        more: BTreeSet<Hash>,
    },
    /// The writer sent the letter because one of the reader arrived.
    Answer {
        both: BTreeSet<Hash>,
        more: BTreeSet<Hash>,
    },
}

impl Report {
    fn both(&self) -> &BTreeSet<Hash> {
        let (Report::Begin { both, .. } | Report::Answer { both, .. }) = self;
        both
    }

    /// Every name that the report states.
    fn names(&self) -> impl Iterator<Item = &Hash> {
        let (Report::Begin { both, more } | Report::Answer { both, more }) = self;
        both.iter().chain(more)
    }

    /// Adds an answer that the same writer sent in the same exchange. The
    /// names of the two add up. The common names of two answers add up also,
    /// because either of the two can arrive first. The common names of a
    /// report that begins give way to those of the answer: the writer took
    /// them from an earlier exchange, and this holder can have lost its store
    /// since then.
    fn join(&mut self, later_both: BTreeSet<Hash>, later_more: BTreeSet<Hash>) {
        match self {
            Report::Begin { both, more } => {
                let mut names = mem::take(both);
                names.append(more);
                names.extend(later_more);
                *self = Report::Answer {
                    both: later_both,
                    more: names,
                };
            }
            Report::Answer { both, more } => {
                both.extend(later_both);
                more.extend(later_more);
            }
        }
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
        Letter {
            report: SignedReport {
                report: self.report,
                key: secret.public(),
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
    last: Last,
    /// Every name that a report stated, to this program or to one that gave
    /// it the name.
    reached: BTreeSet<Hash>,
}

/// What the other holder reported in the present exchange.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Last {
    Unheard,
    /// `report` is the last letter that began, or the first answer that this
    /// holder heard after it started or began, joined with the answers that
    /// arrived after it ([`Report::join`]).
    Heard {
        report: Report,
        then: Then,
    },
}

/// What this holder sent after it heard the report.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Then {
    /// No answer yet to an answer: it sends one where it owes one.
    Nothing,
    /// No answer yet to a letter that began: it sends one, owed or not.
    Asked,
    /// It began again, so the next answer replaces the report.
    Began,
    /// The report of its last answer.
    Answered(Report),
}

impl Peer {
    /// A holder that has sent no report since this program started.
    /// `reached` holds names that [`Peer::names`] gave before, or none.
    #[must_use]
    pub fn new(reached: impl IntoIterator<Item = Hash>) -> Peer {
        Peer {
            last: Last::Unheard,
            reached: reached.into_iter().collect(),
        }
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
        match &self.last {
            Last::Unheard => Ok(true),
            Last::Heard { report, .. } => Ok(!answered(mine, report)?),
        }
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
        let (known, lack) = match &self.last {
            // The names of an earlier run say what to send, and are no
            // report to answer.
            Last::Unheard => (mine.reach()?, mine.lack(&self.reached)?),
            Last::Heard { report, .. } => {
                (under(mine, report.names())?, mine.lack(report.names())?)
            }
        };
        let begins = |both, more| Report::Begin { both, more };
        let letter = write(begins, mine, &known, &lack.objects, print_of, limit)?;
        if let Last::Heard { then, .. } = &mut self.last {
            *then = Then::Began;
        }
        Ok(letter)
    }

    /// The answer to the letters heard, or none where this holder heard
    /// nothing since it began. A letter that begins is always answered once:
    /// its writer then knows what this holder has, and stops owing. After an
    /// answer there is none where this holder owes nothing, or where its
    /// answer would be equal to its last one. A caller asks after each letter
    /// that it hears, and sends what this gives.
    ///
    /// Two holders that each refuse an object of the other owe each other a
    /// letter always. Their answers end, because none is sent twice in one
    /// exchange (SPEC §3, "An exchange"). `print_of` and `limit` are those of
    /// [`Peer::begin`].
    ///
    /// # Errors
    ///
    /// The errors of [`Peer::begin`].
    pub fn answer<E: Schema>(
        &mut self,
        mine: &Dag<E>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Option<Letter>, ProdromeError> {
        let Last::Heard {
            report: heard,
            then,
        } = &mut self.last
        else {
            return Ok(None);
        };
        let silent = match then {
            Then::Began => true,
            Then::Asked => false,
            Then::Nothing | Then::Answered(_) => answered(mine, heard)?,
        };
        if silent {
            return Ok(None);
        }
        let (known, lack) = (under(mine, heard.names())?, mine.lack(heard.names())?);
        let answers = |both, more| Report::Answer { both, more };
        let letter = write(answers, mine, &known, &lack.objects, print_of, limit)?;
        let said = Then::Answered(letter.report.clone());
        if *then == said {
            return Ok(None);
        }
        *then = said;
        Ok(Some(letter))
    }

    /// Takes a report of the other holder, and adds its names to
    /// [`Peer::names`].
    ///
    /// A report that begins replaces what was heard before, so a holder that
    /// lost its store can report less. The first answer after this holder
    /// began replaces it also. Each later answer adds its names, because an
    /// older one can arrive after a newer one.
    pub fn hear(&mut self, report: Report) {
        self.reached.extend(report.names());
        match (&mut self.last, report) {
            (
                Last::Heard {
                    report: heard,
                    then: Then::Nothing | Then::Asked | Then::Answered(_),
                },
                Report::Answer { both, more },
            ) => heard.join(both, more),
            (Last::Unheard | Last::Heard { .. }, report) => {
                let then = match report {
                    Report::Begin { .. } => Then::Asked,
                    Report::Answer { .. } => Then::Nothing,
                };
                self.last = Last::Heard { report, then };
            }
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

/// Whether `report` shows that its writer knows all that a letter can tell:
/// that this holder has each object that `report` calls common, that both
/// have each object that `report` states and this holder has, and that both
/// have the whole of what this holder can send. The writer of a report
/// that names objects and calls none common knows of nothing that both have.
/// It can have left out objects that an earlier run saw reported, and a
/// holder that lost its store since then must say so.
fn answered<E: Schema>(mine: &Dag<E>, report: &Report) -> Result<bool, ProdromeError> {
    let common = under(mine, report.both())?;
    let known = under(mine, report.names())?;
    let sendable = mine.lack(report.names())?.hold;
    let first = report.both().is_empty() && report.names().next().is_some();
    Ok(!first
        && report.both().iter().all(|name| common.contains(name))
        && sendable.iter().all(|name| common.contains(name))
        && known.len() == common.len())
}

/// A letter whose report is `report` of its two lists, `both` and `more`. The
/// other holds `known` of `mine`, and lacks `objects`.
fn write<E: Schema>(
    report: impl FnOnce(BTreeSet<Hash>, BTreeSet<Hash>) -> Report,
    mine: &Dag<E>,
    known: &Reach<'_>,
    objects: &[&Hash],
    print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
    limit: usize,
) -> Result<Letter, ProdromeError> {
    let (sent, prints) = batch(objects, print_of, limit)?;
    let both = known.tips();
    let more = &(&mine.tips() | &under(mine, sent)?.tips()) - &both;
    Ok(Letter {
        report: report(both, more),
        prints,
    })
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
