//! What the verbs print.
//!
//! Every function here is total and returns a `String`: the binary is the only
//! thing that writes to a stream, so a test drives a verb and reads its answer.

use prodrome::event::{TodoEvent, TodoId};
use prodrome::fold::Kind;
use prodrome::fpl::{mk_absent, Lack, Prodrome};
use prodrome::names::{Named, Reads};
use prodrome::registers::Genesis;
use prodrome::view::{list_order, Confidence, Loop, Price, Provisional, Standing, Unlinked};
use prodrome::words::{calls, short};

use crate::price::{iso, Stated};
use crate::waits::{home_of, name, named, node_of, store_name, On, Wait, Waits};
use crate::{Reading, Row};

/// A price as `show` says it, for a todo read from the prodrome `home`: the
/// number, `absent` where the function reads `∅` — absence is not a zero —
/// with the loop and how to end it where the todo is on a loop
/// ([`Loop`](prodrome::view::Loop)), or why the function does not link,
/// with each call's hash beside the word that `names` gives its body.
fn said(price: &Price, home: &Genesis, names: &Named) -> String {
    match price.standing() {
        Standing::Value(Some(value)) => format!("{value:.3}"),
        Standing::Value(None) => "absent".to_owned(),
        Standing::OnLoop(path) => format!("absent: {}", Loop { path, home }),
        Standing::Unknown(nodes) => format!("does not link: {}", Unlinked { nodes, home, names }),
    }
}

/// A price in `list`'s column, five wide: `∅` for absent, `—` for a function
/// that does not link.
fn column(entry: &Row) -> String {
    match entry.value() {
        Ok(Some(value)) => format!("{value:.3}"),
        Ok(None) => "  ∅  ".to_owned(),
        Err(_) => "  —  ".to_owned(),
    }
}

/// What `list` adds to the line of a row on a loop: one mark, because `show`
/// prints the loop and the revise that ends it. Empty for a row on no loop.
fn looped(entry: &Row) -> &'static str {
    match entry.loop_path() {
        Some(_) => "  [on a loop]",
        None => "",
    }
}

/// What `list` adds to the line of a row whose references in force reach,
/// at any depth, a todo of a store that the reading does not hold: one
/// mark, because `show` names the store. A row with the mark can have a
/// number, and a row that reads `∅` without it has no such reference.
fn not_read(waits: &mut Waits, entry: &Row) -> &'static str {
    match waits.not_read(&node_of(entry)) {
        Some(_) => "  [waits on a store not read]",
        None => "",
    }
}

/// Why a row is not the confirmed reading, whole — empty when it is.
fn provisional(entry: &Row) -> String {
    match entry.confidence {
        Confidence::Confirmed => String::new(),
        Confidence::Provisional(reason) => {
            let claimed = format!("claimed {}", entry.claimed());
            let content = "content unconfirmed".to_owned();
            let text = match reason {
                Provisional::Claimed => claimed,
                Provisional::Content => content,
                Provisional::ClaimedAndContent => format!("{claimed}, {content}"),
            };
            format!("  [{text}]")
        }
    }
}

/// The roster a reading was taken under, as the summary line says it.
fn under(untrusted: &[String]) -> String {
    if untrusted.is_empty() {
        "standing behind every writer".to_owned()
    } else {
        format!("untrusted: {}", untrusted.join(", "))
    }
}

/// The open todos at the reading's instant, in §6.7's list order: most
/// urgent first, and the rows with no number after them.
///
/// OPEN AND ALREADY BEGUN. `view::entries` answers for every todo the DAG
/// has ever mentioned, the future's included, because that is what a §6.7 row
/// is. A list of what to do next keeps the rows that exist at `t`
/// ([`Entry::exists_at`]: an event of any kind is dated at or before `t`)
/// and whose outcome at `t` is nothing.
///
/// [`Entry::exists_at`]: prodrome::view::Entry::exists_at
pub fn list(reading: &Reading, waits: &mut Waits) -> String {
    let mut rows: Vec<&Row> = reading
        .rows
        .entries()
        .iter()
        .filter(|entry| entry.is_open() && entry.exists_at(reading.rows.at()))
        .collect();
    rows.sort_by(|a, b| list_order(a, b));

    let mut out = vec![format!(
        "{} open at {} — {}",
        rows.len(),
        iso(reading.rows.at()),
        under(&reading.untrusted)
    )];
    let width = rows
        .iter()
        .map(|entry| entry.key.as_str().len())
        .max()
        .unwrap_or(0);
    for entry in rows {
        out.push(format!(
            "{}  {:width$}  {}{}{}{}",
            column(entry),
            entry.key.as_str(),
            reading.body(&entry.key),
            looped(entry),
            not_read(waits, entry),
            provisional(entry)
        ));
    }
    out.extend(defined(reading));
    out.join("\n")
}

/// The words of the store, as the last lines of `list` say them: one line
/// for each prodrome that holds a `Defined`, as the JSON's `definitions`
/// has one member for each, with the prodrome's genesis where the store
/// holds more than one such prodrome. Each word by name: a word that names
/// one body, a word in conflict with the hash of each body, and a word that
/// only a writer whom the policy does not trust defines.
fn defined(reading: &Reading) -> Vec<String> {
    let names: Vec<_> = reading.rows.names().iter().collect();
    let several = names.len() > 1;
    names
        .into_iter()
        .map(|(prodrome, named)| {
            let words: Vec<String> = named
                .iter()
                .map(|(name, reads)| match reads {
                    Reads::One(_) => name.to_string(),
                    Reads::Conflict(hashes) => {
                        let all: Vec<String> = hashes.iter().map(short).collect();
                        format!("{name} (in conflict: {})", all.join(", "))
                    }
                    Reads::Claimed(claims) => {
                        let by: Vec<String> =
                            claims.iter().map(|(_, actor)| actor.to_string()).collect();
                        format!("{name} (only claimed, by {})", by.join(", "))
                    }
                })
                .collect();
            let label = match (several, prodrome) {
                (false, _) => String::new(),
                (true, Prodrome::Genesis(genesis)) => format!(" in {}", short(genesis)),
                (true, Prodrome::Legacy) => " in the legacy chain".to_owned(),
            };
            format!("defined{label}: {}", words.join(", "))
        })
        .collect()
}

/// A field of `show`: its name in a column of eleven, and its value. A name
/// of eleven characters or more is followed by one space. A field with no
/// value is not printed.
fn field(out: &mut Vec<String>, name: &str, value: impl AsRef<str>) {
    let value = value.as_ref();
    if !value.is_empty() {
        out.push(format!("{name:<10} {value}"));
    }
}

/// The lines of one field, each after the first indented to the column of
/// the values.
fn lines(values: impl IntoIterator<Item = String>) -> String {
    values.into_iter().collect::<Vec<_>>().join("\n           ")
}

/// What the node `wait.on` reads at the reading's instant, as `row`'s line
/// `waits on` says it: its name, its price, and the part of a conflict that
/// holds the reference.
///
/// Where `row` is on a loop whose first step is to the node, the line shows
/// `row`'s own loop, from `row`. A node of a store that the reading does
/// not hold names the store and `--with`. A node that the store of its
/// prodrome does not hold is a todo that no event names: in the row's own
/// prodrome, the row does not link, and in another store, the reference
/// reads `∅` (law 41). A node that reads `∅` because its references reach
/// a store that the reading does not hold names the first such todo.
fn waits_on(waits: &mut Waits, row: &Row, wait: &Wait, names: &Named) -> String {
    let home = home_of(row);
    let shown = named(&wait.on, &home);
    let own = row.loop_path().filter(|path| {
        path.steps
            .first()
            .is_some_and(|step| wait.on == On::Todo(step.to.clone()))
    });
    let price = match (own, &wait.on) {
        (Some(path), _) => format!(
            "absent: {}",
            Loop {
                path,
                home: &row.genesis
            }
        ),
        (None, On::Lacked(Lack::Store { store, entity })) if waits.holds(store) => format!(
            "absent: the store {} holds no todo {entity}",
            store_name(store)
        ),
        (None, On::Lacked(Lack::Store { store, .. })) => format!(
            "absent: no store with the genesis {} was read (--with)",
            store_name(store)
        ),
        (None, On::Lacked(Lack::Entity(node))) => match &node.prodrome {
            Prodrome::Genesis(genesis) => format!(
                "absent: the store {} holds no todo {}",
                short(genesis),
                node.key
            ),
            Prodrome::Legacy => format!("absent: the store holds no todo {}", node.key),
        },
        (None, On::Todo(node)) => match waits.price(node) {
            None => format!(
                "does not link: {}",
                Unlinked {
                    nodes: &prodrome::fpl::Unknown::node(node.clone()),
                    home: &row.genesis,
                    names,
                }
            ),
            Some(price) => match price.standing() {
                Standing::Value(None) if *price.spec() == mk_absent() => {
                    format!("absent: {shown} has no price")
                }
                Standing::Value(None) => match waits.not_read(node) {
                    Some(lack) => format!(
                        "absent: waits on a store not read: {}",
                        named(&On::Lacked(lack), &home)
                    ),
                    None => said(&price, &row.genesis, names),
                },
                Standing::Value(Some(_)) | Standing::OnLoop(_) | Standing::Unknown(_) => {
                    said(&price, &row.genesis, names)
                }
            },
        },
    };
    let share = match &wait.in_conflict {
        Some(share) => format!(" (from {} of {} specs in conflict)", share.held, share.of),
        None => String::new(),
    };
    format!("{shown}  {price}{share}")
}

/// The todos that wait on `row`, by name, and the stores whose todos they
/// are: a reading names only the todos of the stores that it reads.
fn waited_on_by(reading: &Reading, waits: &Waits, row: &Row) -> String {
    let home = home_of(row);
    let names: Vec<String> = waits
        .by(row)
        .iter()
        .map(|other| name(other, &home))
        .collect();
    let of = match reading.others.is_empty() {
        true => "of this store",
        false => "of the stores read",
    };
    match &names[..] {
        [] => String::new(),
        names => format!("{} ({of})", names.join(", ")),
    }
}

/// Where the price `term` of `row` came from, as far as the store knows:
/// the actor and the instant of the last `SpecRevised` of the row's stream
/// that wrote `term`, and its note where it has one. A term whose words are
/// its literal holds no reference that names its source, such as a
/// snapshot, so the note of its write is the one place that names it.
fn priced_by(reading: &Reading, row: &Row, term: &prodrome::term::Term) -> String {
    let written = reading
        .rows
        .nodes()
        .iter()
        .rev()
        .filter(|node| row.stream.contains(node.name()))
        .filter_map(|node| match node.event() {
            Some(TodoEvent::SpecRevised(revised)) if revised.spec == *term => Some(revised),
            Some(
                TodoEvent::SpecRevised(_)
                | TodoEvent::Created(_)
                | TodoEvent::Completed(_)
                | TodoEvent::Cancelled(_)
                | TodoEvent::Reopened(_)
                | TodoEvent::Tended(_)
                | TodoEvent::Authored(_),
            )
            | None => None,
        })
        .next();
    match written {
        None => String::new(),
        Some(revised) if revised.note.is_empty() => {
            format!("{} at {}", revised.actor.as_str(), iso(revised.at))
        }
        Some(revised) => format!(
            "{} at {}: {}",
            revised.actor.as_str(),
            iso(revised.at),
            revised.note
        ),
    }
}

/// One todo in full, `None` when the DAG has never mentioned it.
///
/// The spec prints each call by the word that names its body
/// ([`prodrome::words::Shown`]), and the line `calls` says, for each body
/// that the spec calls, which word names it, or why none does. Then three
/// lines read the todo's references: `stated`, the words that write its
/// spec again; `waits on`, what each todo that it reads
/// reads; and `waited on by`, the todos of the stores of the reading that
/// read it.
pub fn show(reading: &Reading, waits: &mut Waits, todo: &TodoId) -> Option<String> {
    let rows = reading.rows.entries();
    let entry = rows.iter().find(|entry| &entry.key == todo)?;
    let mut out = Vec::new();
    field(&mut out, "todo", entry.key.as_str());
    field(&mut out, "read at", iso(reading.rows.at()));
    field(&mut out, "state", entry.state());
    field(&mut out, "since", entry.at());
    field(&mut out, "claimed", entry.claimed());
    field(
        &mut out,
        "confidence",
        match entry.confidence {
            Confidence::Confirmed => "confirmed".to_owned(),
            Confidence::Provisional(_) => format!("provisional{}", provisional(entry).trim_start()),
        },
    );
    field(&mut out, "created", iso(entry.begun));
    let words = reading.rows.words(entry);
    field(
        &mut out,
        "price",
        said(&entry.price, &entry.genesis, words.named),
    );
    field(&mut out, "spec", words.shown(entry.spec()).to_string());
    field(
        &mut out,
        "calls",
        lines(
            calls(entry.spec())
                .into_iter()
                .map(|hash| words.called(hash).to_string()),
        ),
    );
    let stated = waits.stated(entry, &words);
    field(
        &mut out,
        "stated",
        stated
            .as_ref()
            .map_or(String::new(), |stated| stated.to_string()),
    );
    match &stated {
        Some(Stated::Term(term)) => field(&mut out, "priced by", priced_by(reading, entry, term)),
        Some(
            Stated::Priority(_)
            | Stated::Deadline(_)
            | Stated::As(_)
            | Stated::MostUrgentOf(_)
            | Stated::Call(_)
            | Stated::Snapshot(_),
        )
        | None => {}
    }
    field(
        &mut out,
        "waits on",
        lines(
            waits
                .on(entry)
                .iter()
                .map(|wait| waits_on(waits, entry, wait, words.named)),
        ),
    );
    field(
        &mut out,
        "waited on by",
        waited_on_by(reading, waits, entry),
    );
    field(&mut out, "body", reading.body(todo));
    field(&mut out, "detail", reading.detail(todo));
    field(
        &mut out,
        "content",
        entry
            .content()
            .iter()
            .map(|hash| hash.as_str())
            .collect::<Vec<_>>()
            .join(" "),
    );
    for (kind, names) in &entry.conflicts {
        field(
            &mut out,
            &format!("conflict:{}", Kind::as_str(*kind)),
            names
                .iter()
                .map(|name| name.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    field(
        &mut out,
        "stream",
        lines(entry.stream.iter().map(|name| name.as_str().to_owned())),
    );
    Some(out.join("\n"))
}
