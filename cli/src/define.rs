//! `define`: a word for a body, written as one `Defined` event
//! (`docs/design-kernel-definitions.md`, section 8).
//!
//! The command reads the body once, at the edge: it parses the text as one
//! literal of SPEC §2, writes each word of the store that a `Call` of the
//! body names as the hash that the word names now, and admits the body
//! through `mk_body`. The store itself refuses no `Defined`. The checks
//! here are a courtesy of the command line, and each refusal says what to
//! type instead.

use prodrome::definitions::mk_defined;
use prodrome::event::{Actor, Envelope, Hash};
use prodrome::literal::{parse_literal, Call, Value};
use prodrome::schema::side::Side;
use prodrome::term::schema::signatures;
use prodrome::term::{expand, Body, BodyF, Term, Unexpanded};
use prodrome::word::Word;
use prodrome::words::{short, Words};

use crate::command::Stamp;
use crate::price::unresolved;
use crate::{actor_of, of_definitions, price, writable, Error, Outcome, Store};

/// What the command line says before it writes the first `Defined` of a
/// store (SPEC §4, "A store of todos with definitions").
pub const FIRST: &str = "nothing was written: this would be the first Defined event of the store. \
After it, a program that opens the store at the todo schema alone, such as prodrome 0.11.0, \
reads the Defined event as a file that does not parse, leaves out every write that rests on it, \
and refuses every write to the store. To write it, run the same command with --start-definitions";

/// `define NAME BODY`: one `Defined` that gives the word `name` the body
/// that `text` writes. It answers the hash of the body, which a call holds.
///
/// It refuses, and writes nothing: a name that is no [`Word`] (no
/// identifier, or a text that reads as a hash); a text that is not a body;
/// a word in the body that the store does not define, defines twice, or
/// defines only by a writer whom the policy does not trust; a call in the
/// body whose arguments hold no parameter and do not fit its callee; and
/// the first `Defined` of the store without `start`. On the standard error
/// it prints the hash that each word of the body resolved to, and it warns
/// where the `Defined` replaced a write that gave the word another body,
/// and where the body calls a body that the store does not hold.
///
/// # Errors
///
/// Each refusal above, as [`Error::Usage`], and a store that cannot be
/// read or written.
pub fn define(
    store: &Store,
    name: &str,
    text: &str,
    start: bool,
    stamp: &Stamp,
) -> Result<Outcome, Error> {
    let name = Word::new("NAME", name)?;
    let at = price::instant(stamp.at.as_deref())?;
    let writable = writable(store, at)?;
    let words = writable.words();
    let (body, mut warnings) = body_of(text, &words)?;
    if writable.defines_nothing() && !start {
        return Err(Error::usage(FIRST));
    }
    let actor = Actor::new(actor_of(stamp)?)?;
    for callee in callees(&body) {
        if words.bodies().get(&callee).is_none() {
            warnings.push(format!(
                "the body calls {callee}, which the store does not hold; a call of {name} does not link until the store holds a Defined of that body"
            ));
        }
    }
    let hash = body.hash().clone();
    let written = store.append(of_definitions(mk_defined(
        name.clone(),
        at,
        actor,
        body,
        &stamp.note,
    )))?;
    warnings.extend(replaced(store, &written, &name, &hash)?);
    Ok(Outcome::said(hash.as_str()).warning(warnings))
}

/// What the `Defined` that the object `written` holds replaced, as the
/// warning says it: the bodies of the writes of `name` that its change
/// rests on (its deps), which the store's lock made the heads of the name
/// at the append. A change that replaced no write of another body says
/// nothing.
fn replaced(store: &Store, written: &Hash, name: &Word, hash: &Hash) -> Result<Vec<String>, Error> {
    let dag = store.dag()?;
    let Some(Envelope::Change(change)) = dag.get(written) else {
        return Ok(Vec::new());
    };
    let mut bodies: Vec<Hash> = Vec::new();
    for dep in &change.deps {
        if let Some(Side::Right(defined)) = dag
            .get(dep)
            .and_then(Envelope::event)
            .map(|event| event.side())
        {
            let body = defined.body().body().hash();
            if !bodies.contains(body) {
                bodies.push(body.clone());
            }
        }
    }
    bodies.sort();
    Ok(match bodies.as_slice() {
        [] => Vec::new(),
        [one] if one == hash => Vec::new(),
        [one] => vec![format!(
            "{name} named the body {}; each call written before keeps that body, and a todo follows the new body only after `prodrome revise <ID> --call {name} …`",
            short(one)
        )],
        many => {
            let all: Vec<String> = many.iter().map(short).collect();
            vec![format!(
                "{name} had {} definitions ({}); this one replaces them, and each call written before keeps its body",
                many.len(),
                all.join(", ")
            )]
        }
    })
}

/// The body that `text` writes, where each `Call` of it names the body by
/// a hash or by a word of `words`, with one line for each word that it
/// resolved, `not = 1767cb11…`: what `define` admits, before it writes.
///
/// # Errors
///
/// A text that is no body, a word that `words` does not resolve, and a call
/// whose arguments hold no parameter and do not fit its callee.
pub fn body_of(text: &str, words: &Words<'_>) -> Result<(Body, Vec<String>), Error> {
    let value = parse_literal(text, signatures())
        .map_err(|why| Error::usage(format!("the body does not parse: {why}")))?;
    let mut resolved = Vec::new();
    let value = hashed(value, words, &mut resolved)?;
    closed_calls_fit(&value, words)?;
    let body = Body::from_value(&value)
        .map_err(|why| Error::usage(format!("the body is refused: {why}")))?;
    Ok((body, resolved))
}

/// `value` with the `definition` of each `Call` that names a word written
/// as the hash that the word names now ([`prodrome::names::Named::resolve`]).
fn hashed(value: Value, words: &Words<'_>, resolved: &mut Vec<String>) -> Result<Value, Error> {
    Ok(match value {
        Value::Call(call) => {
            let is_call = call.name == "Call";
            let fields = call
                .fields
                .into_iter()
                .map(|(field, value)| match (is_call, field.as_str(), value) {
                    (true, "definition", Value::Str(word)) => {
                        Ok((field, Value::Str(definition(&word, words, resolved)?)))
                    }
                    (_, _, value) => Ok((field, hashed(value, words, resolved)?)),
                })
                .collect::<Result<Vec<_>, Error>>()?;
            Value::Call(Call::new(call.name, fields))
        }
        Value::Tuple(items) => Value::Tuple(
            items
                .into_iter()
                .map(|item| hashed(item, words, resolved))
                .collect::<Result<_, _>>()?,
        ),
        leaf @ (Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_)) => leaf,
    })
}

/// The hash that the `definition` of a `Call` in a body names: the text
/// itself where it is a hash, and the body of the word otherwise.
fn definition(word: &str, words: &Words<'_>, resolved: &mut Vec<String>) -> Result<String, Error> {
    if let Ok(hash) = Hash::new(word) {
        return Ok(hash.into_string());
    }
    let word = Word::new("Call.definition", word)?;
    let hash = words.named.resolve(&word).map_err(|why| {
        Error::usage(format!(
            "the body calls {word}: {}",
            unresolved(&word, why, "write")
        ))
    })?;
    let line = format!("{word} = {}", short(hash));
    if !resolved.contains(&line) {
        resolved.push(line);
    }
    Ok(hash.as_str().to_owned())
}

/// Each call of the body whose arguments hold no parameter fits its callee
/// now, where the store holds the callee: such a call reads the same at
/// every call of the body, so a call that does not fit now never fits. A
/// call whose arguments hold a parameter is checked at each call of the
/// body, by `--call`.
fn closed_calls_fit(value: &Value, words: &Words<'_>) -> Result<(), Error> {
    match value {
        Value::Call(call) if call.name == "Call" && !holds_parameter(value) => {
            let Ok(term) = Term::from_value(value) else {
                return Ok(());
            };
            match expand(&term, words.bodies(), u128::MAX).finding() {
                Some(finding @ (Unexpanded::Unfit(..) | Unexpanded::TooDeep(_))) => {
                    Err(Error::usage(format!(
                        "the body holds a call that can never fit: {}",
                        words.finding(&finding)
                    )))
                }
                Some(Unexpanded::Undefined(_) | Unexpanded::TooLarge(..)) | None => Ok(()),
            }
        }
        Value::Call(call) => call
            .fields
            .iter()
            .try_for_each(|(_, field)| closed_calls_fit(field, words)),
        Value::Tuple(items) => items
            .iter()
            .try_for_each(|item| closed_calls_fit(item, words)),
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_) => Ok(()),
    }
}

/// Whether `value` holds a parameter, `Arg(…)`.
fn holds_parameter(value: &Value) -> bool {
    match value {
        Value::Call(call) => {
            call.name == "Arg" || call.fields.iter().any(|(_, field)| holds_parameter(field))
        }
        Value::Tuple(items) => items.iter().any(holds_parameter),
        Value::None
        | Value::Bool(_)
        | Value::Int(_)
        | Value::Float(_)
        | Value::Str(_)
        | Value::Datetime(_)
        | Value::Timedelta(_) => false,
    }
}

/// The hash of each body that `body` calls, each once.
fn callees(body: &Body) -> Vec<Hash> {
    let mut found: Vec<Hash> = Vec::new();
    body.draft().cata(|layer| {
        if let BodyF::Call { definition, .. } = layer {
            if !found.contains(&definition) {
                found.push(definition);
            }
        }
    });
    found
}
