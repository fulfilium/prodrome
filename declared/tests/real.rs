//! A real field, written by hand: what a store takes, and what it refuses.

use prodrome_data::event::{canonical, parse_event};
use prodrome_declared::{Datum, Declaration, Declared, Law, Real};

const LEVELS: &str = "Schema(key='probe', events=(Event(name='Measured', fields=(\
    Field(name='probe', type=Text()), Field(name='at', type=Instant()), \
    Field(name='actor', type=Text()), Field(name='level', type=Real()))),), \
    registers=(Register(name='level', order=Total(), inflationary=False, \
    writes=(Write(event='Measured', field='level'),)),))";

fn measured(level: &str) -> String {
    format!("Measured(probe='p', at=datetime(2026, 10, 1, 12, 0), actor='ada', level={level})")
}

/// A probability is stored as the number it is, and printed as a term's
/// number is printed. An integer, `-0.0` and an infinite literal are
/// refused, each with a message that says what to write.
#[test]
fn a_level_is_stored_as_its_number() {
    let schema = Declaration::admit(LEVELS).expect("admitted");
    let event = parse_event::<Declared>(&schema, &measured("0.8")).expect("parses");
    assert_eq!(
        event.data()[3],
        Datum::Real(Real::new(0.8).expect("finite"))
    );
    assert_eq!(
        canonical(&event),
        "Measured(probe='p', at=datetime(2026, 10, 1, 12, 0, 0), actor='ada', level=0.8)"
    );

    let integer = parse_event::<Declared>(&schema, &measured("1")).unwrap_err();
    assert!(integer.to_string().contains("such as 1.0"), "{integer}");
    let negative_zero = parse_event::<Declared>(&schema, &measured("-0.0")).unwrap_err();
    assert!(
        negative_zero.to_string().contains("write 0.0"),
        "{negative_zero}"
    );
    assert!(parse_event::<Declared>(&schema, &measured("1e999")).is_err());

    // From code, -0.0 is the real 0.0, so no store holds two zeros.
    assert_eq!(
        Real::new(-0.0).expect("finite"),
        Real::new(0.0).expect("finite")
    );
    assert!(Real::new(f64::NAN).is_err());
}

/// A machine reads an enum, so a real under a machine is refused under the
/// typing law, and the refusal names the order that reads a real.
#[test]
fn a_real_under_a_machine_is_refused() {
    let text = LEVELS.replace("Total()", "Machine(covers=())");
    let refusal = Declaration::admit(&text).unwrap_err();
    assert_eq!(refusal.law, Law::Typed);
    assert!(
        refusal.detail.contains("Real()") && refusal.detail.contains("Machine()"),
        "{refusal}"
    );
}
