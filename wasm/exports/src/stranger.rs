//! What a stranger sends a page is a set of texts.

use prodrome::change::mk_change;
use prodrome::dag::read_text;
use prodrome::declared::{Declaration, Declared};
use prodrome::event::{canonical_envelope, seal_hash, Actor, Envelope, Hash};
use prodrome::genesis::mk_genesis;
use prodrome::literal::Datetime;
use prodrome::schema::Schema;
use serde_json::{json, Value};

use crate::declared::schema::{Id, Proposal, Says, State, DECLARED};
use crate::Holds;

crate::schema!(Chat, declared);

/// A genesis and one change over it.
fn store() -> [(Hash, String); 2] {
    let genesis: Envelope<Declared> =
        Envelope::Genesis(mk_genesis("inbox", &"0".repeat(32)).expect("a genesis"));
    let root = seal_hash(&genesis);
    let proposal = Proposal {
        proposal: Id("p-1".to_owned()),
        at: Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("a real instant"),
        actor: Actor::new("ada").expect("an actor"),
        says: Says::Moved(State::Standing),
    };
    let schema = Declaration::admit(DECLARED).expect("lawful");
    let event = Declared::from_value(&schema, proposal.to_value()).expect("a declared event");
    let change = Envelope::Change(mk_change(root, vec![], event).expect("a change"));
    [genesis, change].map(|o| (seal_hash(&o), canonical_envelope(&o)))
}

fn tips(chat: &Chat) -> Result<Value, String> {
    crate::tips(chat.0.replica()).map(|text| serde_json::from_str(&text).expect("JSON"))
}

/// A page on the list of texts that `json` writes.
fn open(json: &str) -> Chat {
    Chat::new(DECLARED, json).unwrap_or_else(|_| panic!("opened"))
}

#[test]
fn a_text_that_is_no_object_does_not_stop_the_readings() {
    let [genesis, change] = store();
    let chat = open(&json!([genesis.1, change.1, "junk", ""]).to_string());
    assert_eq!(
        tips(&chat).expect("reads")["tips"],
        json!([change.0.to_hex()])
    );
}

#[test]
fn a_false_text_does_not_hide_the_true_one() {
    let [genesis, change] = store();
    let cut = &change.1[..change.1.len() - 1];
    let chat = open(&json!([genesis.1, cut, change.1]).to_string());
    assert_eq!(
        tips(&chat).expect("reads")["tips"],
        json!([change.0.to_hex()])
    );
}

/// Law 271: a page takes exactly the texts that `read_text` takes, and names
/// each as it does: one form of an object is taken, and no other.
#[test]
fn a_page_takes_the_texts_that_the_library_takes() {
    let [genesis, change] = store();
    let schema = Declaration::admit(DECLARED).expect("lawful");
    let print = &change.1;
    let others = [
        print.replacen(", ", ",  ", 1),
        print.replacen('\'', "\"", 2),
        format!("# a comment\n{print}"),
        format!("{print}\n"),
        format!("({print})"),
    ];
    for text in others.iter().chain([print]) {
        let (name, read) = read_text::<Declared>(&schema, text.as_bytes());
        assert_eq!(read.is_ok(), text == print, "{text}");
        let chat = open(&json!([genesis.1, text]).to_string());
        let tip = if read.is_ok() { name } else { genesis.0 };
        assert_eq!(tips(&chat).expect("reads")["tips"], json!([tip.to_hex()]));
    }
}

/// A JavaScript string can hold half of a surrogate pair, and
/// `JSON.stringify` writes it as an escape.
#[test]
fn half_of_a_surrogate_pair_is_one_more_text_that_is_no_object() {
    let [genesis, change] = store();
    let list = json!([genesis.1, change.1]).to_string();
    let with = format!(r#"["\ud800",{}"#, &list[1..]);
    let chat = open(&with);
    assert_eq!(
        tips(&chat).expect("reads")["tips"],
        json!([change.0.to_hex()])
    );
}
