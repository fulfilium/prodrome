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
//! any other string, and `true`, `false` and `null`, itself. The reader
//! refuses an object that holds one key twice, where `serde_json` keeps the
//! last value, because a key given twice is a malformed argument.

use prodrome::term::DEPTH;
use serde_json::{Map, Value};

/// The most layers of a term within the bound on any path from its root to
/// a leaf. A path holds at most `DEPTH + 1` layers that are not a
/// `Piecewise`. The smart constructors splice a `Piecewise` that stands
/// directly in a `Piecewise`, so at most one `Piecewise` stands above each
/// of them.
pub const LAYERS: usize = 2 * (DEPTH + 1);

/// The most levels of JSON from the object of a layer to the object of its
/// child (`crate::json`). A piece of a `Piecewise` takes three: the array
/// `pieces`, the object of the piece, and the object of the term. A term
/// argument of a call takes three: the array `args`, the object
/// `{"term": …}`, and the object of the term. A member of a `Mean` takes
/// three: the array `members`, the object of the member, and the object of
/// the term. The members of a `Least` or a `Conj` take two: the array
/// `terms` and the object of the term. Each other child, and the head of a
/// `Piecewise`, takes one.
const PER_LAYER: usize = 3;

/// The most levels of JSON that a leaf opens below its own object. The
/// points of a `Curve` take two: the array `points` and the object of a
/// point. A call with no term argument takes two: the array `args` and the
/// object of an argument, such as `{"number": …}`. Each other leaf opens
/// none.
const LEAF: usize = 2;

/// The most levels of JSON around the object of a term in an argument of
/// an export. A link (`crate::linked`) takes four: its object, the array
/// `knots`, the object of a knot, and the object of its standing, whose key
/// `term` holds the term. The list of `stores` takes three: the list, the
/// object of a member, and the object `functions`. The specs of `link`
/// take one.
const AROUND: usize = 4;

/// The most levels of JSON that the reader opens, an empty array or object
/// included: the levels around a term, the object of its root, the levels
/// from each layer to the next on a path of [`LAYERS`] layers, and the
/// levels of the leaf.
pub const LEVELS: usize = AROUND + 1 + PER_LAYER * (LAYERS - 1) + LEAF;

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
                reader.opens(&open)?;
                if reader.closes(b']')? {
                    Value::Array(Vec::new())
                } else {
                    open.push(Open::Array(Vec::new()));
                    continue;
                }
            }
            b'{' => {
                reader.opens(&open)?;
                if reader.closes(b'}')? {
                    Value::Object(Map::new())
                } else {
                    let key = reader.key()?;
                    open.push(Open::Object(Map::new(), key));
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
                    if fields.contains_key(key.as_str()) {
                        return Err(reader.error(&format!("the key {key:?} occurs twice")));
                    }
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

    /// The `[` or the `{` that opens a level below the levels `open`,
    /// taken where the level is within [`LEVELS`].
    fn opens(&mut self, open: &[Open]) -> Result<(), String> {
        if open.len() == LEVELS {
            return Err(self.error(&format!(
                "the JSON nests deeper than {LEVELS} levels, the most that the JSON of a term \
                 within the bound of {DEPTH} levels takes (SPEC §7, \"Depth\")"
            )));
        }
        self.at += 1;
        Ok(())
    }

    /// The refusal of the token that starts at `start`, at the byte where
    /// `serde_json` found the fault.
    fn refused(&self, start: usize, error: &serde_json::Error) -> String {
        let text = error.to_string();
        let place = format!(" at line {} column {}", error.line(), error.column());
        let reason = text.strip_suffix(&place).unwrap_or(&text);
        // On the first line of the token, the column counts its bytes from
        // 1. A malformed string can hold a line break, and a fault after it
        // is placed at the start of the token.
        let at = match error.line() {
            0 | 1 => start + error.column().saturating_sub(1),
            _ => start,
        };
        format!("{reason} (at byte {at})")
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
        let start = self.at;
        match self.token()? {
            "true" => Ok(Value::Bool(true)),
            "false" => Ok(Value::Bool(false)),
            "null" => Ok(Value::Null),
            number => number
                .parse::<serde_json::Number>()
                .map(Value::Number)
                .map_err(|e| self.refused(start, &e)),
        }
    }

    /// A string. A string with no escape and no control character is the
    /// text between its quotes, as `serde_json` reads it, and the reader
    /// takes that text without `serde_json`, which is faster.
    fn string(&mut self) -> Result<String, String> {
        let start = self.at;
        let token = self.token()?;
        match token
            .strip_prefix('"')
            .and_then(|rest| rest.strip_suffix('"'))
        {
            Some(plain) if plain.bytes().all(|byte| byte != b'\\' && byte >= b' ') => {
                Ok(plain.to_owned())
            }
            Some(_) | None => serde_json::from_str(token).map_err(|e| self.refused(start, &e)),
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
    use std::collections::BTreeMap;

    use crate::cases;
    use crate::json::to_json;
    use crate::linked::linked_json;
    use crate::wire::{parse_linked, parse_specs, parse_stores, parse_term};
    use prodrome::event::Hash;
    use prodrome::fpl::Standing;
    use prodrome::fpl::{self, delta_from_hours, parse_iso, Closed, Instant, Linked, Prodrome};
    use prodrome::schedule::Schedule;
    use prodrome::term::{Argument, CurvePoint, KernelF, Member, Term, TermF};
    use proptest::prelude::*;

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

    fn definition() -> Hash {
        Hash::new("ab".repeat(32)).expect("a hash")
    }

    /// A call in its literal form, as `from_json` reads one.
    fn call(args: Vec<Argument<Term>>) -> Term {
        Term::new(TermF::Call {
            definition: definition(),
            args,
        })
    }

    /// One layer over a term, one level deeper than the term.
    #[derive(Debug, Clone, Copy)]
    enum Layer {
        Least,
        Conj,
        Mean,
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

    const LAYERS_DRAWN: [Layer; 13] = [
        Layer::Least,
        Layer::Conj,
        Layer::Mean,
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
    ];

    /// Where a `Piecewise` stands over a layer: nowhere, or with the layer
    /// as its head, or as its piece.
    #[derive(Debug, Clone, Copy)]
    enum Over {
        Nothing,
        Head,
        Piece,
    }

    /// `inner` under `layer`, by its smart constructor. A call is in its
    /// literal form, with the term argument after a number.
    fn layered(layer: Layer, inner: Term) -> Term {
        let span = delta_from_hours(6.0);
        let built = match layer {
            Layer::Least => fpl::mk_least(vec![flat(), inner]),
            Layer::Conj => fpl::mk_conj(vec![inner, flat()], -2.0),
            Layer::Mean => fpl::mk_mean(
                vec![
                    Member {
                        weight: 0.5,
                        term: flat(),
                    },
                    Member {
                        weight: 2.0,
                        term: inner,
                    },
                ],
                -2.0,
            ),
            Layer::Offset => fpl::mk_offset(0.125, inner),
            Layer::Gate => fpl::mk_gate(flat(), inner),
            Layer::Shift => fpl::mk_shift(span, inner),
            Layer::Within => fpl::mk_within(span, 0.5, inner),
            Layer::Importance => fpl::mk_importance(2.0, inner),
            Layer::OffsetBy => fpl::mk_offset_by(flat(), inner),
            Layer::After => fpl::mk_after("alpha".to_owned(), at(1.0), inner, flat(), Some(span)),
            Layer::Recur => fpl::mk_recur("alpha".to_owned(), at(2.0), inner, flat()),
            Layer::Periodic => fpl::mk_periodic(span, at(3.0), inner),
            Layer::Call => Ok(call(vec![Argument::Number(0.25), Argument::Term(inner)])),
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

    /// Each kind of leaf: each layer with no child, and a call whose
    /// arguments are a number, an instant, a span and an entity.
    fn leaves() -> Vec<Term> {
        let point = |hours: f64, value: f64| CurvePoint {
            at: at(hours),
            value,
            label: "a point".to_owned(),
        };
        vec![
            flat(),
            fpl::mk_absent(),
            fpl::mk_decay(0.9, 0.1, at(48.0), delta_from_hours(24.0), Some(at(1.0)))
                .expect("a decay"),
            fpl::mk_curve(vec![point(0.0, 0.25), point(10.0, 0.75)]).expect("a curve"),
            fpl::mk_ref("beta".to_owned()).expect("a key"),
            fpl::mk_ref_in("todos".to_owned(), "gamma".to_owned()).expect("a key"),
            call(vec![Argument::Number(0.25)]),
            call(vec![Argument::At(at(5.0))]),
            call(vec![Argument::Span(delta_from_hours(2.0))]),
            call(vec![Argument::Entity("delta".to_owned())]),
        ]
    }

    fn a_layer() -> impl Strategy<Value = (Layer, Over)> {
        let over = prop::sample::select(vec![Over::Nothing, Over::Head, Over::Piece]);
        (prop::sample::select(LAYERS_DRAWN.to_vec()), over)
    }

    /// A depth up to the bound: at the bound, near it, or any.
    fn a_depth() -> impl Strategy<Value = usize> {
        prop_oneof![Just(DEPTH), DEPTH - 8..=DEPTH, 0..=DEPTH]
    }

    /// A term of each construct, of a depth up to the bound: a leaf of each
    /// kind, under a `Piecewise` or not, and above it one layer for each
    /// level. The layers are drawn one by one, or one layer is drawn and
    /// repeated, so that a chain of each construct, each under the piece
    /// of a `Piecewise`, reaches the most layers and the most levels of
    /// JSON that a term within the bound holds.
    fn a_term_to_the_bound() -> impl Strategy<Value = Term> {
        let leaf = (
            prop::sample::select(leaves()),
            prop::sample::select(vec![Over::Nothing, Over::Head, Over::Piece]),
        )
            .prop_map(|(leaf, over)| scheduled(over, leaf));
        let drawn = a_depth().prop_flat_map(|depth| prop::collection::vec(a_layer(), depth));
        let repeated = (a_depth(), a_layer()).prop_map(|(depth, layer)| vec![layer; depth]);
        (leaf, prop_oneof![drawn, repeated]).prop_map(|(leaf, layers)| {
            layers.into_iter().fold(leaf, |inner, (layer, over)| {
                scheduled(over, layered(layer, inner))
            })
        })
    }

    /// The text of a list of stores whose one member holds the term whose
    /// text is `term` as the function of `a`. A text and not `json!`, which
    /// copies a value by one call for each level.
    fn stores_of(term: &str) -> String {
        format!(r#"[{{"genesis": null, "env": {{}}, "functions": {{"a": {term}}}}}]"#)
    }

    /// The JSON of `term` reads back as `term` through each reader that an
    /// export reads a term with: a term, a link, the specs of `link`, and
    /// the `stores` of `link_in`, `link_node` and `link_nodes`.
    fn crosses(term: &Term) {
        let text = to_json(term).to_string();
        assert_eq!(parse_term("term", &text).as_ref(), Ok(term));
        assert_eq!(
            parse_specs(&format!(r#"{{"a": {text}}}"#)),
            Ok(BTreeMap::from([("a".to_owned(), term.clone())]))
        );
        let stores = parse_stores(&stores_of(&text)).expect("the stores");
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
        /// a term, of each construct and each kind of leaf, reads back as the
        /// term through each reader that an export reads a term with, on a
        /// stack of one MiB.
        #[test]
        fn every_term_within_the_bound_crosses_on_one_mib(term in a_term_to_the_bound()) {
            on_one_mib(|| crosses(&term));
        }
    }

    /// The most levels that `text` opens. The texts of these tests hold no
    /// bracket in a string.
    fn nesting(text: &str) -> usize {
        text.bytes()
            .scan(0usize, |level, byte| {
                match byte {
                    b'[' | b'{' => *level += 1,
                    b']' | b'}' => *level -= 1,
                    _ => {}
                }
                Some(*level)
            })
            .max()
            .unwrap_or(0)
    }

    /// The path that opens the most levels of JSON: `levels` calls, each
    /// the piece of a `Piecewise` and each with the next `Piecewise` as its
    /// one argument, over `leaf` as the piece of a `Piecewise`. Built
    /// without the smart constructors, so that it can be one level beyond
    /// the bound.
    fn deepest(levels: usize, leaf: Term) -> Term {
        let piece = |inner: Term| {
            Term::new(TermF::Kernel(KernelF::Piecewise(Schedule::of(
                flat(),
                BTreeMap::from([(at(4.0), inner)]),
            ))))
        };
        (0..levels).fold(piece(leaf), |inner, _| {
            piece(call(vec![Argument::Term(inner)]))
        })
    }

    /// The text of a link whose one knot holds the term whose text is
    /// `term`, the deepest place in an argument.
    fn in_a_link(term: &str) -> String {
        format!(
            r#"{{"kind": "linked", "head": {{"standing": "loop"}}, "knots": [{{"at": "2026-09-01T05:00:00", "standing": {{"standing": "term", "term": {term}}}}}]}}"#
        )
    }

    /// Law 124: the deepest path of a term at the bound, 193 `Piecewise`
    /// layers and 193 calls over a `Curve` or over a call with a number,
    /// reads through `stores`, `parse_term` and `parse_linked`, and in a
    /// link it opens exactly [`LEVELS`] levels. `parse_linked` refuses it
    /// only because a call is not closed. The same path one level beyond
    /// the bound is refused with the bound. On a stack of one MiB.
    #[test]
    fn the_deepest_path_reads_at_the_bound_and_not_beyond() {
        on_one_mib(|| {
            let curve = leaves().swap_remove(3);
            for leaf in [call(vec![Argument::Number(0.25)]), curve] {
                let term = deepest(DEPTH, leaf.clone());
                assert_eq!(term.depth(), DEPTH);
                let text = to_json(&term).to_string();
                assert_eq!(parse_term("term", &text).as_ref(), Ok(&term));
                let stores = parse_stores(&stores_of(&text)).expect("the stores");
                let member = stores.member(&Prodrome::Legacy).expect("the member");
                assert_eq!(member.specs.get("a"), Some(&term));
                let link = in_a_link(&text);
                assert_eq!(nesting(&link), LEVELS);
                assert_eq!(
                    parse_linked("term", &link),
                    Err("term: linked: a term stretch holds a ref".to_owned())
                );

                let beyond = to_json(&deepest(DEPTH + 1, leaf)).to_string();
                for refusal in [
                    parse_term("term", &beyond).map(drop),
                    parse_stores(&stores_of(&beyond)).map(drop),
                    parse_linked("term", &in_a_link(&beyond)).map(drop),
                ] {
                    let refusal = refusal.expect_err("a term beyond the bound");
                    assert!(refusal.contains(&format!("{DEPTH} levels")), "{refusal}");
                }
            }
        });
    }

    /// Law 124: a term one level beyond the bound, which only `Term::new`
    /// builds, is refused by each reader with the bound in the refusal. A
    /// text that nests one level deeper than the JSON of any term within
    /// the bound is refused with the bound, an empty array or object
    /// counted. A text of offsets just within that limit is refused with
    /// the number of layers, and a text just within it in a field that
    /// holds no term is refused as that field, on a stack of one MiB.
    #[test]
    fn a_term_beyond_the_bound_is_refused_with_the_bound() {
        on_one_mib(|| {
            let at_bound = (0..DEPTH).fold(flat(), |inner, _| layered(Layer::Offset, inner));
            let beyond = Term::new(TermF::Kernel(KernelF::Offset {
                delta: 0.0,
                term: at_bound,
            }));
            let text = to_json(&beyond).to_string();
            for refusal in [
                parse_term("term", &text).map(drop),
                parse_linked("term", &text).map(drop),
                parse_specs(&format!(r#"{{"a": {text}}}"#)).map(drop),
                parse_stores(&stores_of(&text)).map(drop),
            ] {
                let refusal = refusal.expect_err("a term beyond the bound");
                assert!(refusal.contains(&format!("{DEPTH} levels")), "{refusal}");
            }

            for (open, close) in [("[", "]"), (r#"{"a": "#, "}")] {
                let empty = if open == "[" { "[]" } else { "{}" };
                let nested = |levels: usize| {
                    format!(
                        "{}{empty}{}",
                        open.repeat(levels - 1),
                        close.repeat(levels - 1)
                    )
                };
                assert!(read(&nested(LEVELS)).is_ok());
                let refusal = read(&nested(LEVELS + 1)).expect_err("too deep a text");
                assert!(refusal.contains(&format!("{LEVELS} levels")), "{refusal}");
                assert!(refusal.contains(&format!("{DEPTH} levels")), "{refusal}");
            }

            let offsets = |levels: usize| {
                let open = r#"{"kind": "offset", "delta": 0.0, "term": "#.repeat(levels - 1);
                format!(r#"{open}{{"kind": "absent"}}{}"#, "}".repeat(levels - 1))
            };
            let within = parse_term("term", &offsets(LEVELS)).expect_err("too deep a term");
            assert!(within.contains(&format!("{LAYERS} layers")), "{within}");
            assert!(within.contains(&format!("{DEPTH} levels")), "{within}");

            // A text just within the limit in a field of a member that
            // holds no term, of arrays or of objects, is refused as that
            // field. A binding of `env.outcomes` stands four levels in, and
            // `bodies` two.
            let arrays = |levels: usize| format!("{}{}", "[".repeat(levels), "]".repeat(levels));
            let objects = |levels: usize| {
                format!(
                    "{}{{}}{}",
                    r#"{"k": "#.repeat(levels - 1),
                    "}".repeat(levels - 1)
                )
            };
            for deep in [arrays, objects] {
                for member in [
                    format!(
                        r#"{{"genesis": null, "env": {{"outcomes": {{"a": {}}}}}, "functions": {{}}}}"#,
                        deep(LEVELS - 4)
                    ),
                    format!(
                        r#"{{"genesis": null, "env": {{}}, "bodies": {}, "functions": {{}}}}"#,
                        deep(LEVELS - 2)
                    ),
                ] {
                    let member = format!("[{member}]");
                    assert_eq!(nesting(&member), LEVELS);
                    assert!(parse_stores(&member).is_err());
                }
            }
        });
    }

    /// A key given twice in a member of `stores`, or in its environment, is
    /// refused, as `serde_json` refuses a field given twice.
    #[test]
    fn a_key_given_twice_is_refused() {
        for member in [
            r#"{"genesis": null, "env": {}, "functions": {}, "functions": {}}"#,
            r#"{"genesis": null, "genesis": null, "env": {}, "functions": {}}"#,
            r#"{"genesis": null, "env": {}, "env": {}, "functions": {}}"#,
            r#"{"genesis": null, "env": {"outcomes": {}, "outcomes": {}}, "functions": {}}"#,
        ] {
            let refusal = parse_stores(&format!("[{member}]")).expect_err("a key twice");
            assert!(refusal.contains("occurs twice"), "{refusal}");
        }
        let refusal = read(r#"{"a": 1, "a": 2}"#).expect_err("a key twice");
        assert_eq!(refusal, r#"the key "a" occurs twice (at byte 15)"#);
    }

    /// A refusal names the byte of the fault, and the refusal of a call's
    /// argument names its index and its kind, and not its value.
    #[test]
    fn a_refusal_names_its_place_and_not_a_whole_value() {
        assert_eq!(
            read(r#"["ab\qc"]"#).expect_err("an escape that is none"),
            "invalid escape (at byte 5)"
        );
        assert_eq!(
            read("[1, 2x]").expect_err("a number that is none"),
            "invalid number (at byte 5)"
        );
        let long = format!(r#"[{}]"#, vec!["0.5"; 10_000].join(", "));
        let text = format!(
            r#"{{"kind": "call", "definition": "{}", "args": [{{"number": 0.5}}, {{"number": {long}}}]}}"#,
            definition().to_hex()
        );
        let refusal = parse_term("term", &text).expect_err("a malformed argument");
        assert_eq!(
            refusal,
            "term: a call's argument 1 of kind \"number\" is malformed"
        );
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
