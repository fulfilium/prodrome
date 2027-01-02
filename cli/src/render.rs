//! What the verbs print.
//!
//! Every function here is total and returns a `String`: the binary is the only
//! thing that writes to a stream, so a test drives a verb and reads its answer.

use std::collections::{BTreeMap, BTreeSet};

use prodrome::course::{courses, Course};
use prodrome::event::TodoId;
use prodrome::fpl::{instant_of, mk_absent, Lack, Prodrome};
use prodrome::groups::{group_in, in_force, located, Accounted, Located, Moved, Plan, Root, Shape};
use prodrome::names::{Named, Reads};
use prodrome::registers::Genesis;
use prodrome::view::{list_order_by, Confidence, Loop, Price, Provisional, Standing, Unlinked};
use prodrome::waits::On;
use prodrome::words::{calls, short};

use crate::price::{iso, Stated};
use crate::waits::{home_of, name, named, node_of, store_name, Wait, Waits};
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

/// A price in `list`'s column, five wide: the price against the root where
/// the plan has one, else the level that the plan gives the row: `∅` for
/// absent, `—` for a function that does not link.
fn column(plan: &Plan, entry: &Row) -> String {
    match (listed(plan, entry), entry.value()) {
        (Some(number), _) => format!("{number:.3}"),
        (None, Ok(_)) => "  ∅  ".to_owned(),
        (None, Err(_)) => "  —  ".to_owned(),
    }
}

/// The number that `list` prints in a row's price column, at full precision:
/// the price against the root where the plan has one, else the level of the
/// row ([`Plan::level`]), and `None` for a row that reads `∅` or does not link.
pub fn listed(plan: &Plan, entry: &Row) -> Option<f64> {
    let at = located(entry);
    plan.price(&at).or_else(|| plan.level(&at))
}

/// The level of a row where other todos hold it down, so that it is
/// not the row's own reading.
pub fn worked(plan: &Plan, entry: &Row) -> Option<f64> {
    let own = entry.value().ok().flatten();
    plan.level(&located(entry))
        .filter(|level| own != Some(*level))
}

/// The number that orders a row in `list`: its price against the root where
/// the store has a root, else its level.
fn number(plan: &Plan, entry: &Row) -> Option<f64> {
    let at = located(entry);
    match plan.root(&at.0) {
        Root::One(_) => plan.price(&at),
        Root::Several(_) | Root::Missing => plan.level(&at),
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
pub fn list(reading: &Reading, plan: &Plan, waits: &mut Waits) -> String {
    let rows = open_rows(reading, plan);
    let mut out = vec![header(reading, plan, rows.len(), "")];
    let width = rows
        .iter()
        .map(|entry| entry.key.as_str().len())
        .max()
        .unwrap_or(0);
    for entry in rows {
        out.push(format!(
            "{}  {:width$}  {}{}{}{}",
            column(plan, entry),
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

/// The open rows of the reading, in the order of `list`.
fn open_rows<'a>(reading: &'a Reading, plan: &Plan) -> Vec<&'a Row> {
    let mut rows: Vec<&Row> = reading
        .rows
        .entries()
        .iter()
        .filter(|entry| entry.is_open() && entry.exists_at(reading.rows.at()))
        .collect();
    rows.sort_by(|a, b| list_order_by(|entry| number(plan, entry), |_| (), a, b));
    rows
}

/// The first line of `list`: the count, the instant, the roster, and where
/// the store has a root, the root that the prices are against. `then` ends
/// the line, after the root.
fn header(reading: &Reading, plan: &Plan, open: usize, then: &str) -> String {
    let priced = match plan.root(&reading.home()) {
        Root::One(root) => format!(" — priced against the root {root}"),
        Root::Several(_) | Root::Missing => String::new(),
    };
    format!(
        "{open} open at {} — {}{priced}{then}",
        iso(reading.rows.at()),
        under(&reading.untrusted)
    )
}

/// The tree of the root, as `list --groups` says it. A group is a line with
/// its price against the root, its rule in one line, and its own reading:
/// the value of the tree below it over the next 32 days. Below it, its open
/// members, most urgent first, each indented under it. The open todos that
/// no group names come last. Where the store has no root, this is the list
/// of [`list`].
pub fn groups(reading: &Reading, plan: &Plan, waits: &mut Waits) -> String {
    let home = reading.home();
    let tops: Vec<Located> = match plan.root(&home) {
        Root::One(root) => vec![(home, root)],
        Root::Several(roots) => roots.into_iter().map(|root| (home.clone(), root)).collect(),
        Root::Missing => return list(reading, plan, waits),
    };
    let rows = open_rows(reading, plan);
    let mut out = vec![header(
        reading,
        plan,
        rows.len(),
        " — each group by its rule",
    )];
    let mut shown = BTreeSet::new();
    for top in tops {
        if let Some(shape) = plan.shape(&top) {
            tree(reading, plan, waits, &shape, 0, &mut shown, &mut out);
        }
    }
    let rest: Vec<&Row> = rows
        .into_iter()
        .filter(|entry| !shown.contains(&located(entry)))
        .collect();
    if !rest.is_empty() {
        out.push("not in the tree:".to_owned());
        for entry in rest {
            out.push(leaf(reading, plan, waits, entry, 1));
        }
    }
    out.extend(defined(reading));
    out.join("\n")
}

/// The lines of `shape` and of what is below it, each `depth` levels in.
fn tree(
    reading: &Reading,
    plan: &Plan,
    waits: &mut Waits,
    shape: &Shape,
    depth: usize,
    shown: &mut BTreeSet<Located>,
    out: &mut Vec<String>,
) {
    let indent = "  ".repeat(depth);
    let entry = shape.at().and_then(|at| {
        reading
            .rows
            .entries()
            .iter()
            .find(|entry| located(entry) == *at)
    });
    match (shape, entry) {
        (Shape::Group { at, group, members }, Some(entry)) => {
            shown.insert(at.clone());
            let read = plan
                .reading(at)
                .map_or("∅".to_owned(), |value| format!("{value:.3}"));
            out.push(format!(
                "{}  {indent}{}  {}  [reads {read}]{}",
                column(plan, entry),
                at.1,
                group.rule(),
                provisional(entry)
            ));
            let mut below: Vec<&Shape> = members.iter().collect();
            below.sort_by(|a, b| {
                let price = |shape: &Shape| {
                    shape
                        .at()
                        .and_then(|at| plan.price(at))
                        .unwrap_or(f64::INFINITY)
                };
                price(a)
                    .total_cmp(&price(b))
                    .then_with(|| a.at().cmp(&b.at()))
            });
            for member in below {
                tree(reading, plan, waits, member, depth + 1, shown, out);
            }
        }
        (Shape::Leaf(at), Some(entry)) if entry.is_open() => {
            shown.insert(at.clone());
            out.push(leaf(reading, plan, waits, entry, depth));
        }
        (Shape::Loop((_, id)), _) => {
            out.push(format!("       {indent}{id}  [on a loop of groups]"));
        }
        // A member that is done, cancelled, or that the store does not hold.
        (Shape::Group { .. } | Shape::Leaf(_) | Shape::Lacking(_), _) => {}
    }
}

/// The line of an open todo that is not a group, `depth` levels in.
fn leaf(reading: &Reading, plan: &Plan, waits: &mut Waits, entry: &Row, depth: usize) -> String {
    format!(
        "{}  {}{}  {}{}{}{}",
        column(plan, entry),
        "  ".repeat(depth),
        entry.key,
        reading.body(&entry.key),
        looped(entry),
        not_read(waits, entry),
        provisional(entry)
    )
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

/// What a todo does for the goal `goal`, in levels: the level now, the level
/// with the todo done, and the missed level where the todo has a deadline or
/// recurs.
pub fn works_for(goal: &TodoId, moved: &Moved) -> String {
    let level =
        |level: Option<f64>| level.map_or("absent".to_owned(), |level| format!("{level:.3}"));
    let missed = moved
        .missed
        .map_or(String::new(), |missed| format!(", missed {missed:.3}"));
    format!(
        "{goal}: now {}, done {}{missed}",
        level(moved.now),
        level(moved.done)
    )
}

/// The deadline of each course of a todo ([`courses`]).
fn deadlines(reading: &Reading, entry: &Row) -> String {
    lines(
        courses(entry, reading.rows.stores())
            .into_iter()
            .filter_map(|course| match course {
                Course::Due(due) => Some(prodrome::fpl::iso(due.end)),
                Course::Recurs { .. } => None,
            }),
    )
}

/// Each todo that holds a goal down, with the part of the level that it takes,
/// and what the goal misses that no todo explains. Empty for a todo that no
/// other one holds down, and for a group.
fn held_down(held: Option<&Accounted<Located>>) -> String {
    match held {
        Some(Accounted::Todo(account)) if !account.factors.is_empty() => lines(
            account
                .factors
                .iter()
                .map(|((_, todo), leaves)| format!("{todo}: by {:.1}%", 100.0 * (1.0 - leaves)))
                .chain([format!("no todo explains: {:.3}", 1.0 - account.full)]),
        ),
        Some(Accounted::Todo(_) | Accounted::Group { .. }) | None => String::new(),
    }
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

/// Where the price of `row` came from, as far as the store knows: for each
/// write that the reading of its spec register names ([`Waits::priced`]),
/// and whose spec has the words `--term`, one line with the write's actor,
/// its instant and its note, where it has one. A term whose words are its
/// literal holds no reference that names its source, such as a snapshot,
/// so the note of its write is the one place that names it.
fn priced_by(waits: &Waits<'_>, row: &Row, words: &prodrome::words::Words<'_>) -> String {
    lines(
        waits
            .priced(row)
            .iter()
            .filter(|priced| matches!(Stated::of_term(&priced.spec, words), Some(Stated::Term(_))))
            .map(|priced| match priced.note.as_str() {
                "" => format!("{} at {}", priced.actor, iso(priced.at)),
                note => format!("{} at {}: {note}", priced.actor, iso(priced.at)),
            }),
    )
}

/// One todo in full, `None` when the DAG has never mentioned it.
///
/// The spec prints each call by the word that names its body
/// ([`prodrome::words::Shown`]), and the line `calls` says, for each body
/// that the spec calls, which word names it, or why none does. Where the work of
/// other todos changes the level of the todo, the line `level` gives the
/// level. Where the store
/// has a root, the line `plan price` gives the price against it, and where the
/// todo is a group, the line `rule` gives its rule in words. Then three lines
/// read the todo's references: `stated`, the words that write its
/// spec again; `waits on`, what each todo that it reads
/// reads; and `waited on by`, the todos of the stores of the reading that
/// read it.
pub fn show(
    reading: &Reading,
    plan: &Plan,
    moved: &BTreeMap<TodoId, Moved>,
    held: Option<&Accounted<Located>>,
    waits: &mut Waits,
    todo: &TodoId,
) -> Option<String> {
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
    field(
        &mut out,
        "level",
        worked(plan, entry).map_or(String::new(), |level| format!("{level:.3}")),
    );
    field(
        &mut out,
        "plan price",
        match (plan.root(&reading.home()), plan.price(&located(entry))) {
            (Root::One(root), Some(price)) => format!("{price:.3} against the root {root}"),
            (Root::One(_) | Root::Several(_) | Root::Missing, _) => String::new(),
        },
    );
    field(&mut out, "spec", words.shown(entry.spec()).to_string());
    field(
        &mut out,
        "rule",
        group_in(
            reading.rows.stores(),
            &reading.home(),
            in_force(entry.spec(), instant_of(reading.rows.at())),
        )
        .map_or(String::new(), |group| group.rule()),
    );
    field(&mut out, "deadline", deadlines(reading, entry));
    field(
        &mut out,
        "holds down",
        lines(moved.iter().map(|(goal, moved)| works_for(goal, moved))),
    );
    field(&mut out, "held down", held_down(held));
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
    field(&mut out, "priced by", priced_by(waits, entry, &words));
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
            .map(|hash| hash.to_hex())
            .collect::<Vec<_>>()
            .join(" "),
    );
    for (kind, names) in &entry.conflicts {
        field(
            &mut out,
            &format!("conflict:{kind}"),
            names
                .iter()
                .map(|name| name.to_hex())
                .collect::<Vec<_>>()
                .join(" "),
        );
    }
    field(
        &mut out,
        "stream",
        lines(entry.stream.iter().map(|name| name.to_hex())),
    );
    Some(out.join("\n"))
}
