//! The curves of a document, drawn by the evaluation of the library.
//!
//! Above each image of a curve, the document has a comment that names what
//! the image shows:
//!
//! ```text
//! <!-- curve: bread from 2026-09-07 to 2026-09-28 -->
//! ![what the curve shows, in words](curves/bread.svg)
//! ```
//!
//! [`drawings`] reads these pairs. [`Drawing::svg`] opens the store in the
//! working directory and draws one function of time: at each instant, the
//! level of the todo that a reading of the store at that instant gives, from
//! the writes up to it. So the curve before the last write is the history,
//! and the curve after it is what the store expects if nobody does more.
//! Between two writes the reading is one series of
//! `Plan::level_series_with` (SPEC §7.6), which holds every bend and jump.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use chrono::Duration;
use prodrome::breaks::Knot;
use prodrome::event::TodoId;
use prodrome::fpl::{datetime_of, instant_of, Instant, Prodrome};
use prodrome::groups::{Moves, Plan};
use prodrome::policy::Untrusted;
use prodrome_cli::others::Others;
use prodrome_cli::price::instant;
use prodrome_cli::{Reading, Store};

/// One image of a document: the todo, the interval, and the file of the image
/// relative to the document.
#[derive(Debug)]
pub struct Drawing {
    pub line: usize,
    pub file: String,
    todo: TodoId,
    from: Instant,
    to: Instant,
}

/// Each drawing of `text`, in order.
///
/// # Panics
///
/// A comment that is not in the form above, or that has no image under it.
pub fn drawings(text: &str) -> Vec<Drawing> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| {
            let named = line.strip_prefix("<!-- curve: ")?;
            let line = index + 1;
            let words: Vec<&str> = named.split(' ').collect();
            let [todo, "from", from, "to", to, "-->"] = words[..] else {
                panic!("line {line}: a curve is `<!-- curve: TODO from DAY to DAY -->`");
            };
            let file = lines
                .get(index + 1)
                .and_then(|image| image.strip_prefix("!["))
                .and_then(|image| image.split_once("]("))
                .and_then(|(_, file)| file.strip_suffix(')'))
                .unwrap_or_else(|| panic!("line {line}: the image is on the next line"));
            let day = |text| instant_of(instant(Some(text)).expect("an ISO day"));
            Some(Drawing {
                line,
                file: file.to_owned(),
                todo: TodoId::new(todo).expect("the name of a todo"),
                from: day(from),
                to: day(to),
            })
        })
        .collect()
}

impl Drawing {
    /// The image, from the store in the working directory.
    pub fn svg(&self) -> String {
        let store = prodrome_cli::open(Path::new("."), Untrusted::none()).expect("a store");
        let writes = read(&store, self.to);
        let mut starts: BTreeSet<Instant> = writes
            .rows
            .nodes()
            .iter()
            .filter_map(|node| node.event().map(|event| instant_of(event.at())))
            .filter(|at| (self.from..self.to).contains(at))
            .collect();
        starts.insert(self.from);
        let ends = starts
            .iter()
            .skip(1)
            .map(|next| *next - Duration::seconds(1))
            .chain([self.to]);
        let knots: Vec<Knot> = starts
            .iter()
            .zip(ends)
            .flat_map(|(from, to)| self.between(&store, *from, to))
            .collect();
        self.draw(&knots)
    }

    /// The level over `[from, to]`, an interval with no write after `from`.
    fn between(&self, store: &Store, from: Instant, to: Instant) -> Vec<Knot> {
        let reading = read(store, from);
        let rows = &reading.rows;
        let state = prodrome::registers::fold(rows.nodes());
        Plan::level_series_with(
            rows.entries(),
            &(reading.home(), self.todo.clone()),
            (from, to),
            from,
            &Moves::of(rows.entries()),
            rows.stores(),
            |prodrome, at| {
                let genesis = match prodrome {
                    Prodrome::Genesis(genesis) => Some(*genesis),
                    Prodrome::Legacy => None,
                };
                state
                    .prodromes()
                    .get(&genesis)
                    .map(|events| prodrome::fold::env(events, at, &Untrusted::none()))
                    .unwrap_or_default()
            },
        )
        .expect("the level of the todo")
        .knots
    }

    fn draw(&self, knots: &[Knot]) -> String {
        let span = (self.to - self.from).num_seconds() as f64;
        let x =
            |at: Instant| LEFT + (RIGHT - LEFT) * ((at - self.from).num_seconds() as f64 / span);
        let y = |value: f64| BOTTOM - (BOTTOM - TOP) * value;
        let mut svg = String::new();
        let mut put = |line: String| writeln!(svg, "{line}").expect("a string takes each write");
        let day = |at: Instant| at.format("%-d %b").to_string();
        let title = format!(
            "The value of {} from {} to {}",
            self.todo.as_str(),
            self.from.format("%-d %b %Y"),
            self.to.format("%-d %b %Y")
        );
        put(format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" width="{WIDTH}" height="{HEIGHT}" role="img" font-family="system-ui, sans-serif" font-size="12">"#
        ));
        put(format!("<title>{title}</title>"));
        put(format!(
            r##"<rect width="{WIDTH}" height="{HEIGHT}" fill="#ffffff"/>"##
        ));
        put(format!(
            r##"<text x="{LEFT}" y="22" fill="#191919" font-size="14" font-weight="600">{}</text>"##,
            self.todo.as_str()
        ));
        for (value, label) in [
            (0.0, "0"),
            (0.25, "0.25"),
            (0.5, "0.5"),
            (0.75, "0.75"),
            (1.0, "1"),
        ] {
            let (up, ink) = (y(value), if value == 0.0 { "#999999" } else { "#e5e5e5" });
            put(format!(
                r#"<path d="M{LEFT} {up:.1}H{RIGHT}" stroke="{ink}"/>"#
            ));
            put(format!(
                r##"<text x="{:.1}" y="{:.1}" fill="#666666" text-anchor="end">{label}</text>"##,
                LEFT - 8.0,
                up + 4.0
            ));
        }
        let days = (self.to - self.from).num_days();
        for tick in (0..=days).step_by(usize::try_from(days / 6 + 1).expect("a number of days")) {
            let at = self.from + Duration::days(tick);
            put(format!(
                r##"<text x="{:.1}" y="{:.1}" fill="#666666" text-anchor="middle">{}</text>"##,
                x(at),
                BOTTOM + 20.0,
                day(at)
            ));
        }
        let mut path = String::new();
        let mut before: Option<f64> = None;
        for Knot { at, value } in knots {
            if let Some(value) = value {
                let verb = if before.is_some() { 'L' } else { 'M' };
                write!(path, "{verb}{:.1} {:.1}", x(*at), y(*value)).expect("a string");
            }
            before = *value;
        }
        put(format!(
            r##"<path d="{path}" fill="none" stroke="#257de0" stroke-width="2" stroke-linejoin="round" stroke-linecap="round"/>"##
        ));
        put("</svg>".to_owned());
        svg
    }
}

const WIDTH: f64 = 640.0;
const HEIGHT: f64 = 230.0;
const LEFT: f64 = 48.0;
const RIGHT: f64 = 616.0;
const TOP: f64 = 42.0;
const BOTTOM: f64 = 190.0;

fn read(store: &Store, at: Instant) -> Reading {
    let at = datetime_of(at).expect("a day of the calendar");
    prodrome_cli::read(store, at, Others::none()).expect("the store reads")
}
