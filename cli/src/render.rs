//! What the verbs print.
//!
//! Every function here is total and returns a `String`: the binary is the only
//! thing that writes to a stream, so a test drives a verb and reads its answer.

use std::collections::BTreeSet;

use prodrome::event::TodoId;
use prodrome::fold::Kind;
use prodrome::fpl::{mk_absent, print_term};
use prodrome::view::{list_order, Confidence, Loop, Provisional, Unlinked};

use crate::price::iso;
use crate::waits::{home_of, node_of, Wait, Waits};
use crate::{Reading, Row};

/// A price as `show` says it: the number, `absent` where the function reads
/// `∅` — absence is not a zero — with the loop and how to end it where the
/// todo is on a loop ([`Loop`](prodrome::view::Loop)), or why the function
/// does not link.
fn priced(entry: &Row) -> String {
    match (entry.value(), entry.looped()) {
        (Ok(Some(value)), _) => format!("{value:.3}"),
        (Ok(None), Some(looped)) => format!("absent: {looped}"),
        (Ok(None), None) => "absent".to_owned(),
        (Err(unlinked), _) => format!("does not link: {unlinked}"),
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
pub fn list(reading: &Reading) -> String {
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
            "{}  {:width$}  {}{}{}",
            column(entry),
            entry.key.as_str(),
            reading.body(&entry.key),
            looped(entry),
            provisional(entry)
        ));
    }
    out.join("\n")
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
/// `row`'s own loop, from `row`. A node that the reading does not hold is a
/// todo that its prodrome does not hold, and the row does not link.
fn waits_on(rows: &[Row], row: &Row, wait: &Wait) -> String {
    let name = wait.on.shown_from(&home_of(row));
    let target = rows.iter().find(|other| node_of(other) == wait.on);
    let own = row
        .loop_path()
        .filter(|path| path.steps.first().is_some_and(|step| step.to == wait.on));
    let price = match (own, target) {
        (Some(path), _) => format!(
            "absent: {}",
            Loop {
                path,
                home: &row.genesis
            }
        ),
        (None, Some(target)) if target.value() == Ok(None) && *target.spec() == mk_absent() => {
            format!("absent: {name} has no price")
        }
        (None, Some(target)) => priced(target),
        (None, None) => format!(
            "does not link: {}",
            Unlinked {
                nodes: &BTreeSet::from([wait.on.clone()]),
                home: &row.genesis
            }
        ),
    };
    let share = match &wait.in_conflict {
        Some(share) => format!(" (from {} of {} specs in conflict)", share.held, share.of),
        None => String::new(),
    };
    format!("{name}  {price}{share}")
}

/// The todos that wait on `row`, by name, and the store whose todos they
/// are: a reading names only the todos of the store that it reads.
fn waited_on_by(rows: &[Row], waits: &Waits, row: &Row) -> String {
    let home = home_of(row);
    let names: Vec<String> = waits
        .by(rows, row)
        .into_iter()
        .map(|other| node_of(other).shown_from(&home))
        .collect();
    match &names[..] {
        [] => String::new(),
        names => format!("{} (of this store)", names.join(", ")),
    }
}

/// One todo in full, `None` when the DAG has never mentioned it.
///
/// After the spec, three lines read the todo's references: `stated`, the
/// words that write its spec again; `waits on`, what each todo that it reads
/// reads; and `waited on by`, the todos of the store that read it.
pub fn show(reading: &Reading, waits: &Waits, todo: &TodoId) -> Option<String> {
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
    field(&mut out, "price", priced(entry));
    field(&mut out, "spec", print_term(entry.spec()));
    field(
        &mut out,
        "stated",
        waits
            .stated(entry)
            .map_or(String::new(), |stated| stated.to_string()),
    );
    field(
        &mut out,
        "waits on",
        lines(
            waits
                .on(entry)
                .iter()
                .map(|wait| waits_on(rows, entry, wait)),
        ),
    );
    field(&mut out, "waited on by", waited_on_by(rows, waits, entry));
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
