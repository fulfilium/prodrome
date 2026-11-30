//! The reader of the JSON text of an argument that holds a term. It keeps
//! the arrays and the objects that it has opened on a stack of its own, on
//! the heap, so that the depth of the text costs it no depth of the call
//! stack.
//!
//! `serde_json` reads a value by one call for each level of nesting, and
//! it refuses text that nests more than 128 levels. The JSON of a term
//! (`crate::json`) takes up to three levels for each layer of the term, so
//! a term that the link gives nests deeper than that. This reader admits
//! the text of every term within the bound on the depth of a term (SPEC
//! §7, "Depth"), and it refuses deeper text with an error that names the
//! bound. A string, a number and a literal read here as they read in
//! `serde_json::from_str`: `serde_json` reads each number and each string
//! with an escape or a control character, and the reader takes the text of
//! any other string, and `true`, `false` and `null`, itself.

use prodrome::term::DEPTH;
use serde_json::{Map, Value};

/// The most layers of a term within the bound on any path from its root to
/// a leaf. A path holds at most `DEPTH + 1` layers that are not a
/// `Piecewise`. The smart constructors splice a `Piecewise` that stands
/// directly in a `Piecewise`, so at most one `Piecewise` stands above each
/// of them.
pub const LAYERS: usize = 2 * (DEPTH + 1);

/// The most levels of JSON between the object of a layer and the object
/// of its child: a piece of a `Piecewise` and a term argument of a call
/// are each an array, an object in the array, and the object of the term.
const PER_LAYER: usize = 3;

/// The most levels of JSON around the object of a term in an argument of
/// an export: the object of a link, its knots, a knot and its standing
/// (`crate::linked`). The list of `stores`, a member and its `functions`
/// take one level less.
const AROUND: usize = 4;

/// The most levels of JSON that the reader opens: the levels around a
/// term, the object of its root, and the levels below each layer on the
/// deepest path.
pub const LEVELS: usize = AROUND + 1 + PER_LAYER * (LAYERS - 1);

/// The value of `text`, read with a stack of its own.
///
/// # Errors
///
/// Text that is not one JSON value, or a value that nests more than
/// [`LEVELS`] levels.
pub fn read(text: &str) -> Result<Value, String> {
    let mut reader = Reader { text, at: 0 };
    let mut open: Vec<Open> = Vec::new();
    loop {
        let mut value = match reader.peek()? {
            b'[' => {
                reader.at += 1;
                if reader.closes(b']')? {
                    Value::Array(Vec::new())
                } else {
                    reader.opens(&mut open, Open::Array(Vec::new()))?;
                    continue;
                }
            }
            b'{' => {
                reader.at += 1;
                if reader.closes(b'}')? {
                    Value::Object(Map::new())
                } else {
                    let key = reader.key()?;
                    reader.opens(&mut open, Open::Object(Map::new(), key))?;
                    continue;
                }
            }
            _ => reader.scalar()?,
        };
        // Put the value into the array or the object that holds it, and
        // close each one that ends after it.
        loop {
            let Some(mut holder) = open.pop() else {
                return reader.end().map(|()| value);
            };
            let next = match &mut holder {
                Open::Array(items) => {
                    items.push(value);
                    reader.after_item(b']')?
                }
                Open::Object(fields, key) => {
                    fields.insert(std::mem::take(key), value);
                    let next = reader.after_item(b'}')?;
                    if let Next::Item = next {
                        *key = reader.key()?;
                    }
                    next
                }
            };
            match next {
                Next::Item => {
                    open.push(holder);
                    break;
                }
                Next::Close => value = holder.closed(),
            }
        }
    }
}

/// An array or an object that the reader has opened and not closed: its
/// items so far, and for an object the key of the value that it reads next.
enum Open {
    Array(Vec<Value>),
    Object(Map<String, Value>, String),
}

impl Open {
    fn closed(self) -> Value {
        match self {
            Open::Array(items) => Value::Array(items),
            Open::Object(fields, _) => Value::Object(fields),
        }
    }
}

/// What follows an item of an array or an object.
enum Next {
    Item,
    Close,
}

/// The text and the byte at which the reader reads next.
struct Reader<'a> {
    text: &'a str,
    at: usize,
}

impl<'a> Reader<'a> {
    fn error(&self, what: &dyn std::fmt::Display) -> String {
        format!("{what} (at byte {})", self.at)
    }

    /// The white space before the next byte, taken.
    fn space(&mut self) {
        let rest = &self.text.as_bytes()[self.at..];
        self.at += rest
            .iter()
            .take_while(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\r'))
            .count();
    }

    /// The next byte after white space, without taking it.
    fn peek(&mut self) -> Result<u8, String> {
        self.space();
        self.text
            .as_bytes()
            .get(self.at)
            .copied()
            .ok_or_else(|| self.error(&"the text ends"))
    }

    /// Whether `close` comes next, taken if it does.
    fn closes(&mut self, close: u8) -> Result<bool, String> {
        let closes = self.peek()? == close;
        if closes {
            self.at += 1;
        }
        Ok(closes)
    }

    fn opens(&self, open: &mut Vec<Open>, one: Open) -> Result<(), String> {
        if open.len() == LEVELS {
            return Err(self.error(&format!(
                "the JSON nests deeper than {LEVELS} levels, the most that the JSON of a term \
                 within the bound of {DEPTH} levels takes (SPEC §7, \"Depth\")"
            )));
        }
        open.push(one);
        Ok(())
    }

    /// A `,` before the next item, or `close`, taken.
    fn after_item(&mut self, close: u8) -> Result<Next, String> {
        let next = match self.peek()? {
            b',' => Next::Item,
            byte if byte == close => Next::Close,
            _ => {
                return Err(self.error(&format!("expected `,` or `{}`", char::from(close))));
            }
        };
        self.at += 1;
        Ok(next)
    }

    /// A key of an object and the `:` after it.
    fn key(&mut self) -> Result<String, String> {
        if self.peek()? != b'"' {
            return Err(self.error(&"expected a key"));
        }
        let key = self.string()?;
        if self.peek()? != b':' {
            return Err(self.error(&"expected `:`"));
        }
        self.at += 1;
        Ok(key)
    }

    /// A string, a number, `true`, `false` or `null`, as `serde_json`
    /// reads it.
    fn scalar(&mut self) -> Result<Value, String> {
        if self.peek()? == b'"' {
            return self.string().map(Value::String);
        }
        match self.token()? {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "null" => Ok(Value::Null),
            number => number
                .parse::<serde_json::Number>()
                .map(Value::Number)
                .map_err(|e| self.error(&e)),
        }
    }

    /// A string. A string with no escape and no control character is the
    /// text between its quotes, as `serde_json` reads it, and the reader
    /// takes that text without `serde_json`, which is faster.
    fn string(&mut self) -> Result<String, String> {
        let token = self.token()?;
        match token
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            Some(plain) if plain.bytes().all(|byte| byte != b'\\' && byte >= b' ') => {
                Ok(plain.to_owned())
            }
            Some(_) | None => serde_json::from_str(token).map_err(|e| self.error(&e)),
        }
    }

    /// The text of the next string, number, `true`, `false` or `null`,
    /// taken: from a `"` to the `"` that ends the string, or else the run
    /// of the characters that a number or a literal holds. The caller
    /// refuses a text that is not one.
    fn token(&mut self) -> Result<&'a str, String> {
        let text = self.text;
        let start = self.at;
        let bytes = &text.as_bytes()[start..];
        let length = if bytes.first() == Some(&b'"') {
            let mut end = 1;
            loop {
                match bytes.get(end) {
                    Some(b'"') => break end + 1,
                    Some(b'\\') => end += 2,
                    Some(_) => end += 1,
                    None => return Err(self.error(&"a string does not end")),
                }
            }
        } else {
            bytes
                .iter()
                .take_while(|byte| {
                    byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'+' | b'.')
                })
                .count()
        };
        self.at += length;
        // Each end is a character boundary: the byte before it is the
        // closing `"` of a string, or an ASCII character of a number or a
        // literal, or the token is empty.
        Ok(&text[start..self.at])
    }

    /// The end of the text, after white space only.
    fn end(&mut self) -> Result<(), String> {
        self.space();
        if self.at == self.text.len() {
            Ok(())
        } else {
            Err(self.error(&"trailing characters"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cases;
    use std::collections::BTreeMap;

    use crate::json::to_json;
    use crate::linked::linked_json;
    use crate::wire::{parse_linked, parse_specs, parse_stores, parse_term};
    use prodrome::event::Hash;
    use prodrome::fpl::Standing;
    use prodrome::fpl::{self, delta_from_hours, parse_iso, Closed, Instant, Linked, Prodrome};
    use prodrome::schedule::Schedule;
    use prodrome::term::{Argument, KernelF, Term, TermF};
    use proptest::prelude::*;
    use serde_json::json;

    /// `f` on a thread with a stack of one MiB, the stack of a program built
    /// for `wasm32-unknown-unknown`.
    fn on_one_mib<T: Send>(f: impl FnOnce() -> T + Send) -> T {
        std::thread::scope(|scope| {
            std::thread::Builder::new()
                .stack_size(1 << 20)
                .spawn_scoped(scope, f)
                .expect("a thread")
                .join()
                .expect("no overflow on a stack of one MiB")
        })
    }

    fn at(hours: f64) -> Instant {
        let origin = parse_iso("2026-09-01T00:00:00").expect("an instant");
        fpl::advance(origin, delta_from_hours(hours))
    }

    fn flat() -> Term {
        fpl::mk_flat(0.5).expect("a unit")
    }

    /// One layer over a term, one level deeper than the term.
    #[derive(Debug, Clone, Copy)]
    enum Layer {
        Least,
        Conj,
        Offset,
        Gate,
        Shift,
        Within,
        Importance,
        OffsetBy,
        After,
        Recur,
        Periodic,
        Call,
    }

    /// Where a `Piecewise` stands over a layer: nowhere, or with the layer
    /// as its head, or as its piece.
    #[derive(Debug, Clone, Copy)]
    enum Over {
        Nothing,
        Head,
        Piece,
    }

    /// `inner` under `layer`, by its smart constructor. A call is in its
    /// literal form, as `from_json` reads one, with a term argument.
    fn layered(layer: Layer, inner: Term) -> Term {
        let span = delta_from_hours(6.0);
        let built = match layer {
            Layer::Least => fpl::mk_least(vec![flat(), inner]),
            Layer::Conj => fpl::mk_conj(vec![inner, flat()], -2.0),
            Layer::Offset => fpl::mk_offset(0.125, inner),
            Layer::Gate => fpl::mk_gate(flat(), inner),
            Layer::Shift => fpl::mk_shift(span, inner),
            Layer::Within => fpl::mk_within(span, 0.5, inner),
            Layer::Importance => fpl::mk_importance(2.0, inner),
            Layer::OffsetBy => fpl::mk_offset_by(flat(), inner),
            Layer::After => fpl::mk_after("alpha".to_owned(), at(1.0), inner, flat(), Some(span)),
            Layer::Recur => fpl::mk_recur("alpha".to_owned(), at(2.0), inner, flat()),
            Layer::Periodic => fpl::mk_periodic(span, at(3.0), inner),
            Layer::Call => Ok(Term::new(TermF::Call {
                definition: Hash::new("ab".repeat(32)).expect("a hash"),
                args: vec![Argument::Number(0.25), Argument::Term(inner)],
            })),
        };
        built.expect("a layer within the bound")
    }

    /// `inner` under a `Piecewise` where `over` puts one.
    fn scheduled(over: Over, inner: Term) -> Term {
        let built = match over {
            Over::Nothing => return inner,
            Over::Head => fpl::mk_piecewise(inner, vec![(at(4.0), flat())]),
            Over::Piece => fpl::mk_piecewise(flat(), vec![(at(4.0), inner)]),
        };
        built.expect("a schedule within the bound")
    }

    fn a_layer() -> impl Strategy<Value = (Layer, Over)> {
        let layer = prop::sample::select(vec![
            Layer::Least,
            Layer::Conj,
            Layer::Offset,
            Layer::Gate,
            Layer::Shift,
            Layer::Within,
            Layer::Importance,
            Layer::OffsetBy,
            Layer::After,
            Layer::Recur,
            Layer::Periodic,
            Layer::Call,
        ]);
        let over = prop::sample::select(vec![Over::Nothing, Over::Head, Over::Piece]);
        (layer, over)
    }

    fn a_leaf() -> impl Strategy<Value = Term> {
        prop::sample::select(vec![
            flat(),
            fpl::mk_absent(),
            fpl::mk_ref("beta".to_owned()).expect("a key"),
            fpl::mk_ref_in("todos".to_owned(), "gamma".to_owned()).expect("a key"),
            scheduled(Over::Piece, fpl::mk_absent()),
        ])
    }

    /// A term of each construct, of a depth up to the bound, and at the
    /// bound for about half of the terms: a leaf under one layer for each
    /// level, with a `Piecewise` over some of the layers.
    fn a_term_to_the_bound() -> impl Strategy<Value = Term> {
        let depth = prop_oneof![Just(DEPTH), 0..=DEPTH];
        let layers = depth.prop_flat_map(|depth| prop::collection::vec(a_layer(), depth));
        (a_leaf(), layers).prop_map(|(leaf, layers)| {
            layers.into_iter().fold(leaf, |inner, (layer, over)| {
                scheduled(over, layered(layer, inner))
            })
        })
    }

    /// The JSON of `term` reads back as `term` through each reader that an
    /// export reads a term with: a term, a link, the specs of `link`, and
    /// the `stores` of `link_in`, `link_node` and `link_nodes`.
    fn crosses(term: &Term) {
        let json = to_json(term);
        let text = json.to_string();
        assert_eq!(parse_term("term", &text).as_ref(), Ok(term));
        let specs = json!({"a": json}).to_string();
        assert_eq!(
            parse_specs(&specs),
            Ok(BTreeMap::from([("a".to_owned(), term.clone())]))
        );
        let stores = json!([{"genesis": null, "env": {}, "functions": {"a": json}}]).to_string();
        let stores = parse_stores(&stores).expect("the stores");
        let member = stores.member(&Prodrome::Legacy).expect("the member");
        assert_eq!(member.specs.get("a"), Some(term));
        if let Some(closed) = Closed::of(term) {
            assert_eq!(
                parse_linked("term", &text),
                Ok(Linked::from(closed.clone()))
            );
            let linked = Linked::new(Schedule::of(
                Standing::OnLoop,
                BTreeMap::from([(at(5.0), Standing::Term(closed))]),
            ));
            let text = linked_json(&linked).to_string();
            assert_eq!(parse_linked("term", &text), Ok(linked));
        }
    }

    proptest! {
        #![proptest_config(cases::cases(64))]

        /// Law 124: the JSON of every term within the bound on the depth of
        /// a term, of each construct, reads back as the term through each
        /// reader that an export reads a term with, on a stack of one MiB.
        #[test]
        fn every_term_within_the_bound_crosses_on_one_mib(term in a_term_to_the_bound()) {
            on_one_mib(|| crosses(&term));
        }
    }

    /// Law 124: a term one level beyond the bound, which only `Term::new`
    /// builds, is refused by each reader with the bound in the refusal. A
    /// text that nests one level deeper than the JSON of any term within
    /// the bound is refused with the bound. A text of offsets just within
    /// that limit is refused with the number of layers, and a text just
    /// within it in a field that holds no term is refused as that field,
    /// on a stack of one MiB.
    #[test]
    fn a_term_beyond_the_bound_is_refused_with_the_bound() {
        on_one_mib(|| {
            let at_bound = (0..DEPTH).fold(flat(), |inner, _| layered(Layer::Offset, inner));
            let beyond = Term::new(TermF::Kernel(KernelF::Offset {
                delta: 0.0,
                term: at_bound,
            }));
            let json = to_json(&beyond);
            let text = json.to_string();
            let specs = json!({"a": json}).to_string();
            let stores =
                json!([{"genesis": null, "env": {}, "functions": {"a": json}}]).to_string();
            for refusal in [
                parse_term("term", &text).map(drop),
                parse_linked("term", &text).map(drop),
                parse_specs(&specs).map(drop),
                parse_stores(&stores).map(drop),
            ] {
                let refusal = refusal.expect_err("a term beyond the bound");
                assert!(refusal.contains(&format!("{DEPTH} levels")), "{refusal}");
            }

            let offsets = |levels: usize| {
                let open = r#"{"kind": "offset", "delta": 0.0, "term": "#.repeat(levels - 1);
                format!(r#"{open}{{"kind": "absent"}}{}"#, "}".repeat(levels - 1))
            };
            let within = parse_term("term", &offsets(LEVELS)).expect_err("too deep a term");
            assert!(within.contains(&format!("{LAYERS} layers")), "{within}");
            assert!(within.contains(&format!("{DEPTH} levels")), "{within}");
            let beyond = parse_term("term", &offsets(LEVELS + 1)).expect_err("too deep a text");
            assert!(beyond.contains(&format!("{LEVELS} levels")), "{beyond}");
            assert!(beyond.contains(&format!("{DEPTH} levels")), "{beyond}");

            // A text just within the limit in a field of a member that
            // holds no term is refused as that field.
            let arrays = format!("{}{}", "[".repeat(LEVELS - 3), "]".repeat(LEVELS - 3));
            for member in [
                format!(
                    r#"{{"genesis": null, "env": {{"outcomes": {{"a": {arrays}}}}}, "functions": {{}}}}"#
                ),
                format!(
                    r#"{{"genesis": null, "env": {{}}, "bodies": {arrays}, "functions": {{}}}}"#
                ),
            ] {
                assert!(parse_stores(&format!("[{member}]")).is_err());
            }
        });
    }

    /// The reader reads what `serde_json` reads, and refuses what it
    /// refuses.
    #[test]
    fn the_reader_reads_as_serde_json_reads() {
        for text in [
            r#"{"a": [1, -2.5e3, "x\"\\y\u00e9", true, false, null, {}, []], "b": {"c": 18446744073709551615}}"#,
            " [ ] ",
            "0",
            r#""\ud83d\ude00""#,
            r#"{"a": 1, "a": 2}"#,
        ] {
            let ours = read(text).map_err(drop);
            let theirs = serde_json::from_str::<Value>(text).map_err(drop);
            assert_eq!(ours, theirs, "{text}");
        }
        for text in [
            "",
            "[1,]",
            "{\"a\" 1}",
            "[1 2]",
            "{1: 2}",
            "[\"x]",
            "1 2",
            "[",
            "{\"a\":}",
            "nul",
            "1e999",
            "[01]",
        ] {
            assert!(read(text).is_err(), "{text}");
            assert!(serde_json::from_str::<Value>(text).is_err(), "{text}");
        }
    }
}
