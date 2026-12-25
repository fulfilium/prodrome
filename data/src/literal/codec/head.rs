//! The table of a schema's constructors with a head of fields in front and
//! a tail of fields behind.
//!
//! An event of a schema prints as `Constructor(<head fields>, <own fields>)`,
//! or `Constructor(<head fields>, <own fields>, <tail fields>)` when the
//! schema has a tail.
//! A schema whose kinds are derived sums lists their constructors with the
//! head fields of every event in front of each constructor's own fields.
//! [`headed_constructors!`] builds that table when the program compiles, so
//! a hand-written schema does not copy the sums' constructors.

/// Builds the table of the constructors of `sums`, each with the fields of
/// `head` in front of its own fields and the fields of `tail` behind them,
/// when the program compiles. The value
/// is a `&'static [Constructor]`, such as `Stored::EVENTS`. `#[derive(Literal)]`
/// uses this macro for the table of a record with a sum and of a body.
///
/// Each of `sums` is a `&[Constructor]`, such as `Literal::CONSTRUCTORS` of a
/// derived sum, and the table lists them one after the other. Each head
/// field is a string literal. The program does not compile if a head field
/// has the name of a field of a constructor, because a call would then hold
/// the name twice.
///
/// A `sums` expression is a constant, so it does not name a type parameter.
///
/// ```
/// use prodrome_data::literal::codec::{headed_constructors, Constructor, Literal};
///
/// #[derive(Literal)]
/// #[literal(crate = prodrome_data)]
/// enum Kind {
///     Opened { title: String },
///     Closed { why: String },
/// }
///
/// const EVENTS: &[Constructor] = headed_constructors!(
///     head: ["at", "actor"],
///     sums: [<Kind as Literal>::CONSTRUCTORS],
/// );
///
/// assert_eq!(EVENTS[0], ("Opened", &["at", "actor", "title"][..]));
/// assert_eq!(EVENTS[1], ("Closed", &["at", "actor", "why"][..]));
/// ```
///
/// A tail goes after the fields of each constructor. A record that holds a sum
/// prints the head, the fields of the sum's variant, then its own tail:
///
/// ```
/// use prodrome_data::literal::codec::{headed_constructors, Constructor, Literal};
///
/// #[derive(Literal)]
/// #[literal(crate = prodrome_data)]
/// enum Kind {
///     Opened { title: String },
///     Paused,
/// }
///
/// const EVENTS: &[Constructor] = headed_constructors!(
///     head: ["at"],
///     sums: [<Kind as Literal>::CONSTRUCTORS],
///     tail: ["words"],
/// );
///
/// assert_eq!(EVENTS[0], ("Opened", &["at", "title", "words"][..]));
/// assert_eq!(EVENTS[1], ("Paused", &["at", "words"][..]));
/// ```
///
/// A head field that a constructor also has is refused:
///
/// ```compile_fail
/// use prodrome_data::literal::codec::{headed_constructors, Constructor};
///
/// const EVENTS: &[Constructor] = headed_constructors!(
///     head: ["at"],
///     sums: [&[("Opened", &["at", "title"])]],
/// );
/// let _ = EVENTS;
/// ```
#[macro_export]
macro_rules! headed_constructors {
    (
        head: [$($head:literal),* $(,)?],
        sums: [$($sum:expr),+ $(,)?]
        $(, tail: [$($tail:literal),* $(,)?])?
        $(,)?
    ) => {{
        const PARTS: &[&[$crate::literal::codec::Constructor]] = &[$($sum),+];
        const JOINED: [$crate::literal::codec::Constructor; $crate::literal::codec::joined_len(PARTS)] =
            $crate::literal::codec::joined(PARTS);
        const ARMS: &[$crate::literal::codec::Constructor] = &JOINED;
        const HEAD: &[&str] = &[$($head),*];
        const TAIL: &[&str] = &[$($($tail),*)?];
        const NAMES: [&str; $crate::literal::codec::headed_len(HEAD, ARMS, TAIL)] =
            $crate::literal::codec::headed_names(HEAD, ARMS, TAIL);
        const TABLE: [$crate::literal::codec::Constructor; ARMS.len()] = {
            $(
                ::std::assert!(
                    !$crate::literal::codec::names_field(ARMS, $head),
                    ::std::concat!(
                        "the head field `",
                        $head,
                        "` is also a field of a constructor: give one of them another \
                         name with #[literal(rename = \"...\")]"
                    )
                );
            )*
            $($(
                ::std::assert!(
                    !$crate::literal::codec::names_field(ARMS, $tail),
                    ::std::concat!(
                        "the tail field `",
                        $tail,
                        "` is also a field of a constructor: give one of them another \
                         name with #[literal(rename = \"...\")]"
                    )
                );
            )*)?
            $crate::literal::codec::headed_table(&NAMES, HEAD.len(), TAIL.len(), ARMS)
        };
        &TABLE
    }};
}
