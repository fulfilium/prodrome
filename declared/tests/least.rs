//! A count that only grows, written by hand: a total order with a least
//! value.

use prodrome_data::event::parse_event;
use prodrome_declared::{Datum, Declaration, Declared, Law};

const CELLS: &str = "Schema(key='claim', events=(Event(name='Tested', fields=(\
    Field(name='claim', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='cells', type=Integer()))),), \
    registers=(Register(name='cells', order=Total(least=0), inflationary=True, \
    writes=(Write(event='Tested', field='cells'),)),))";

fn tested(cells: &str) -> String {
    format!("Tested(claim='c', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', cells={cells})")
}

/// A count of tested cells starts at 0 and never goes down. The same count
/// under `Total()` is refused, and the refusal says to declare `least`.
#[test]
fn a_count_of_cells_starts_at_zero() {
    let schema = Declaration::admit(CELLS).expect("admitted");
    let cells = schema.register("cells").expect("a register");
    assert!(schema.inflationary(cells));
    assert_eq!(schema.least(cells), Some(&Datum::Integer(0)));
    assert!(parse_event::<Declared>(&schema, &tested("3")).is_ok());
    assert!(parse_event::<Declared>(&schema, &tested("0")).is_ok());
    let below = parse_event::<Declared>(&schema, &tested("-1")).unwrap_err();
    assert!(below.to_string().contains("least value 0"), "{below}");

    let without = CELLS.replace("Total(least=0)", "Total()");
    let refusal = Declaration::admit(&without).unwrap_err();
    assert_eq!(refusal.law, Law::Bottom);
    assert!(refusal.detail.contains("Total(least=0)"), "{refusal}");

    // A real least value over an integer field is refused, and the refusal
    // says which least value each field type takes.
    let real = CELLS.replace("Total(least=0)", "Total(least=0.0)");
    let refusal = Declaration::admit(&real).unwrap_err();
    assert_eq!(refusal.law, Law::Typed);
    assert!(refusal.detail.contains("such as 0,"), "{refusal}");
}
