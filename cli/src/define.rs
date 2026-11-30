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
use prodrome::event::{Actor, Hash, Name};
use prodrome::literal::{parse_literal, Call, Value};
use prodrome::names::Reads;
use prodrome::term::schema::signatures;
use prodrome::term::{Body, BodyF};
use prodrome::words::{short, Words};

use crate::command::Stamp;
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
/// It refuses, and writes nothing: a word that is no identifier, or that is
/// 64 lowercase hex characters and so reads as a hash in `--call`; a text
/// that is not a body; a word in the body that the store does not define,
/// defines twice, or defines only by a writer whom the policy does not
/// trust; and the first `Defined` of the store without `start`. It warns,
/// on the standard error, where the word named another body, and where the
/// body calls a body that the store does not hold.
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
    let name = Name::new("NAME", name)?;
    if Hash::new(name.as_str()).is_ok() {
        return Err(Error::usage(format!(
            "{name}: a word of 64 lowercase hex characters reads as a hash in --call; choose another word"
        )));
    }
    let writable = writable(store)?;
    let words = writable.words();
    let body = body_of(text, &words)?;
    if writable.defines_nothing() && !start {
        return Err(Error::usage(FIRST));
    }
    let at = price::instant(stamp.at.as_deref())?;
    let actor = Actor::new(actor_of(stamp)?)?;

    let mut warnings = Vec::new();
    match words.named.reads(&name) {
        Some(Reads::One(old)) if old != body.hash() => warnings.push(format!(
            "{name} named the body {}; each call written before keeps that body, and a todo follows the new body only after `prodrome revise <ID> --call {name} …`",
            short(old)
        )),
        Some(Reads::Conflict(old)) => warnings.push(format!(
            "{name} had {} definitions; this one replaces each of them that the store holds, and each call written before keeps its body",
            old.len()
        )),
        Some(Reads::One(_) | Reads::Claimed(_)) | None => {}
    }
    for callee in callees(&body) {
        if words.bodies.get(&callee).is_none() {
            warnings.push(format!(
                "the body calls {callee}, which the store does not hold; a call of {name} does not link until the store holds a Defined of that body"
            ));
        }
    }
    let hash = body.hash().clone();
    store.append(of_definitions(mk_defined(
        name,
        at,
        actor,
        body,
        &stamp.note,
    )))?;
    Ok(Outcome::said(hash.as_str()).warning(warnings))
}

/// The body that `text` writes, where each `Call` of it names the body by
/// a hash or by a word of `words`.
fn body_of(text: &str, words: &Words<'_>) -> Result<Body, Error> {
    let value = parse_literal(text, signatures())
        .map_err(|why| Error::usage(format!("the body does not parse: {why}")))?;
    let value = hashed(value, words)?;
    Body::from_value(&value).map_err(|why| Error::usage(format!("the body is refused: {why}")))
}

/// `value` with the `definition` of each `Call` that names a word written
/// as the hash that the word names now.
fn hashed(value: Value, words: &Words<'_>) -> Result<Value, Error> {
    Ok(match value {
        Value::Call(call) => {
            let is_call = call.name == "Call";
            let fields = call
                .fields
                .into_iter()
                .map(|(field, value)| match (is_call, field.as_str(), value) {
                    (true, "definition", Value::Str(word)) => {
                        Ok((field, Value::Str(definition(&word, words)?)))
                    }
                    (_, _, value) => Ok((field, hashed(value, words)?)),
                })
                .collect::<Result<Vec<_>, Error>>()?;
            Value::Call(Call::new(call.name, fields))
        }
        Value::Tuple(items) => Value::Tuple(
            items
                .into_iter()
                .map(|item| hashed(item, words))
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
fn definition(word: &str, words: &Words<'_>) -> Result<String, Error> {
    if Hash::new(word).is_ok() {
        return Ok(word.to_owned());
    }
    let name = Name::new("Call.definition", word)?;
    match words.named.reads(&name) {
        Some(Reads::One(hash)) => Ok(hash.as_str().to_owned()),
        Some(Reads::Conflict(hashes)) => {
            let all: Vec<&str> = hashes.iter().map(Hash::as_str).collect();
            Err(Error::usage(format!(
                "the body calls {name}, which has {} definitions, which writers wrote without seeing each other: {}; write the hash of the one you mean",
                hashes.len(),
                all.join(", ")
            )))
        }
        Some(Reads::Claimed(claims)) => {
            let all: Vec<String> = claims
                .iter()
                .map(|(hash, actor)| format!("{actor} claims {hash}"))
                .collect();
            Err(Error::usage(format!(
                "the body calls {name}, and no Defined of {name} binds under this reading, because the policy does not trust its writer: {}; write that hash to call the body anyway",
                all.join(", ")
            )))
        }
        None => Err(Error::usage(format!(
            "the body calls {name}, which the store does not define; define {name} first, or write the hash of a body"
        ))),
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
