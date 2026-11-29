//! SPEC §7.2 over `conformance/link.py`: a few specs, the terms that name
//! them, the schedule of standings that each links to with the EXACT print
//! of each closed term, its readings at a few instants to 1e-9, a reference
//! to an unknown todo, and a loop with its path. Written by hand from the
//! laws in `fpl_laws.rs`, and frozen like every other vector.

use crate::common;

use std::collections::BTreeMap;

use common::vectors::{call, each, field, maybe_text, moment, strings, text_at, vectors};
use prodrome::fpl::{
    fulfillment, instant_of, link_term, loop_path, parse_term, print_term, Env, Member, Node,
    Outcome, Prodrome, Read, Standing, Stores,
};
use prodrome::term::Term;

/// A print, parsed, and checked to print back byte for byte (§9.1).
fn term_of(print: &str) -> Term {
    let term = parse_term(print).unwrap_or_else(|e| panic!("cannot parse {print}: {e}"));
    assert_eq!(print_term(&term), print, "print ∘ parse");
    term
}

/// Law 14 and law 93 against the vectors: each case links, at every
/// instant, to the schedule of standings that the vector gives.
#[test]
fn every_reference_links_to_its_standings_and_reads_its_samples() {
    let data = vectors("link.py");
    let specs: BTreeMap<String, Term> = each(&data, "specs")
        .iter()
        .map(|spec| {
            (
                text_at(spec, "todo").to_owned(),
                term_of(text_at(spec, "term")),
            )
        })
        .collect();
    let env = Env {
        outcomes: each(&data, "env")
            .iter()
            .map(|bound| {
                let at = instant_of(moment(field(bound, "at")));
                let outcome = match text_at(bound, "kind") {
                    "Completed" => Outcome::Completed(at),
                    "Cancelled" => Outcome::Cancelled(at),
                    other => panic!("unknown env kind {other:?}"),
                };
                (text_at(bound, "todo").to_owned(), [Some(outcome)].into())
            })
            .collect(),
        ..Env::new()
    };
    let stores = Stores::new().with(
        Prodrome::Legacy,
        Member {
            specs,
            env: env.clone(),
        },
    );

    let cases = each(&data, "cases");
    assert_eq!(cases.len(), 9, "the vector file lost cases");
    let (mut terms, mut unknown, mut samples, mut paths) = (0usize, 0usize, 0usize, 0usize);
    for case in cases {
        let print = text_at(case, "term");
        let linked = link_term(&term_of(print), &Prodrome::Legacy, &stores);
        let stretches = each(case, "standings");
        let schedule = linked.schedule();
        assert_eq!(
            stretches.len(),
            1 + schedule.knots().len(),
            "{print}: stretches"
        );
        let mine = std::iter::once((None, schedule.head()))
            .chain(schedule.knots().iter().map(|(at, s)| (Some(*at), s)));
        for (stretch, (at, standing)) in stretches.iter().zip(mine) {
            call(stretch, "Stretch");
            let from = field(stretch, "at");
            assert_eq!(
                at,
                from.as_call().map(|_| instant_of(moment(from))),
                "{print}: the start of a stretch"
            );
            match (text_at(stretch, "standing"), standing) {
                ("term", Standing::Term(closed)) => {
                    let expected = maybe_text(field(stretch, "linked")).expect("a linked print");
                    assert_eq!(print_term(&closed.term()), expected, "{print}: linked");
                    terms += 1;
                }
                ("loop", Standing::OnLoop) => {}
                ("unknown", Standing::Unknown(nodes)) => {
                    let keys: Vec<String> =
                        nodes.nodes.iter().map(|node| node.key.clone()).collect();
                    assert_eq!(keys, strings(stretch, "unknown"), "{print}: unknown");
                    assert_eq!(maybe_text(field(stretch, "linked")), None, "{print}");
                    unknown += 1;
                }
                (kind, standing) => {
                    panic!("{print}: the vector reads {kind}, the link {standing:?}")
                }
            }
        }
        for sample in each(case, "samples") {
            let now = instant_of(moment(field(sample, "now")));
            let Standing::Term(closed) = linked.at(now) else {
                panic!("{print} at {now}: a sample reads a term");
            };
            common::reading(
                "fulfillment",
                fulfillment(closed, now, &env),
                field(sample, "value"),
            )
            .unwrap_or_else(|e| panic!("{print} at {now}: {e}"));
            samples += 1;
        }
        let path = field(case, "path");
        if path.as_call().is_some() {
            call(path, "LoopPath");
            let todo = Node::new(Prodrome::Legacy, text_at(path, "todo"));
            let at = instant_of(moment(field(path, "at")));
            let mine = loop_path(&stores, &todo, at).expect("the todo is on a loop");
            let theirs: Vec<(String, &str)> = each(path, "steps")
                .iter()
                .map(|step| (text_at(step, "to").to_owned(), text_at(step, "read")))
                .collect();
            let mine: Vec<(String, &str)> = mine
                .steps
                .iter()
                .map(|step| {
                    let read = match step.read {
                        Read::SameInstant => "same-instant",
                        Read::Moved => "moved",
                    };
                    (step.to.key.clone(), read)
                })
                .collect();
            assert_eq!(mine, theirs, "{print}: the loop path");
            paths += 1;
        }
    }
    assert_eq!((terms, unknown, paths), (8, 1, 1));
    println!("link.py: {terms} terms, {unknown} unknown, {paths} paths, {samples} samples");
}
