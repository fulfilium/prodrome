//! The exchange of two holders of one store (SPEC §3, "An exchange"): each
//! tells the other what it holds, and sends the objects that the other
//! lacks.
//!
//! A store is a set of objects, and the exchange is the union of two sets.
//! A letter only ever adds objects, so the letters can be lost, repeated and
//! reordered.

use std::collections::BTreeSet;

use crate::dag::{read_canonical, Dag, Reach};
use crate::sign::Secret;
use prodrome_data::event::Hash;
use prodrome_data::literal::codec::{Literal, Record};
use prodrome_data::literal::{print_literal, ProdromeError, Table};
use prodrome_data::schema::Schema;
use prodrome_data::sign::{PublicKey, Said, Signature};

/// What a holder says it holds: each name in `both` or `more`, and
/// everything that these names rest on.
#[derive(Debug, Clone, Default, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data)]
pub struct Report {
    /// The names that the writer knows the reader to hold also, by the
    /// reader's last report. It is empty where the writer has no report.
    pub both: BTreeSet<Hash>,
    /// The other names.
    pub more: BTreeSet<Hash>,
}

impl Report {
    /// Every name that the report states.
    fn names(&self) -> impl Iterator<Item = &Hash> {
        self.both.iter().chain(&self.more)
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
    Report::CONSTRUCTOR,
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

/// The last report that was heard.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Last {
    Unheard,
    Said(Report),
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

    /// The letter that this holder, whose objects are `mine`, owes, or none
    /// where the other knows all that a letter can tell. The answer depends
    /// only on the arguments: a caller that asks again gets the same letter,
    /// and the caller decides when to send it again.
    ///
    /// A caller keeps two rules (SPEC §3, "An exchange"). When the transport
    /// connects, it sends [`Peer::letter`], owed or not. When it answers a
    /// letter that it heard, it does not send a letter equal to the last one
    /// that it sent. That one waits for the caller's clock. Without this
    /// rule, two holders that each refuse an object of the other answer each
    /// other for ever.
    ///
    /// A holder of no object that has heard nothing owes a letter also, so
    /// that a program that starts with an empty store asks for the objects.
    ///
    /// # Errors
    ///
    /// The errors of [`Peer::letter`].
    pub fn tell<E: Schema>(
        &self,
        mine: &Dag<E>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Option<Letter>, ProdromeError> {
        let owed = match &self.last {
            Last::Unheard => true,
            Last::Said(report) => !answered(mine, report)?,
        };
        owed.then(|| self.letter(mine, print_of, limit)).transpose()
    }

    /// The letter for the other holder as it stands, owed or not.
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
    pub fn letter<E: Schema>(
        &self,
        mine: &Dag<E>,
        print_of: impl Fn(&Hash) -> Option<Vec<u8>>,
        limit: usize,
    ) -> Result<Letter, ProdromeError> {
        let (known, lack) = match &self.last {
            // The names of an earlier run say what to send, and are no
            // report to answer.
            Last::Unheard => (mine.reach()?, mine.lack(&self.reached)?),
            Last::Said(report) => (under(mine, report.names())?, mine.lack(report.names())?),
        };
        let (sent, prints) = batch(&lack.objects, print_of, limit)?;
        let both = known.tips();
        let more = &(&mine.tips() | &under(mine, sent)?.tips()) - &both;
        Ok(Letter {
            report: Report { both, more },
            prints,
        })
    }

    /// Takes a report of the other holder in place of the last one, and
    /// adds its names to [`Peer::names`].
    pub fn hear(&mut self, report: Report) {
        self.reached.extend(report.names());
        self.last = Last::Said(report);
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
/// The last report stays.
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
/// have the whole of what this holder can send. A report that names objects
/// and calls none common is the first of its writer, who left out the
/// objects that an earlier run saw reported. A holder that lost its store
/// has none of them, and must say so.
fn answered<E: Schema>(mine: &Dag<E>, report: &Report) -> Result<bool, ProdromeError> {
    let common = under(mine, &report.both)?;
    let known = under(mine, report.names())?;
    let sendable = mine.lack(report.names())?.hold;
    let first = report.both.is_empty() && !report.more.is_empty();
    Ok(!first
        && report.both.iter().all(|name| common.contains(name))
        && sendable.iter().all(|name| common.contains(name))
        && known.len() == common.len())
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
