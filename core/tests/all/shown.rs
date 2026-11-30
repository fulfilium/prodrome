//! One printer of terms (SPEC §6.7, "The words of a row"): a term with no
//! call prints, with its calls by name, as its canonical print.

use prodrome::fpl::print_term;
use prodrome::names::Named;
use prodrome::words::Shown;
use proptest::prelude::*;

use crate::common::terms::a_term;

proptest! {
    #![proptest_config(crate::common::cases::cases(256))]

    /// For every generated term, which holds no call, the words that a
    /// reader prints for it are its canonical print, whatever the names.
    #[test]
    fn a_term_with_no_call_shows_as_its_print(term in a_term()) {
        let shown = Shown { term: &term, named: Named::none() }.to_string();
        prop_assert_eq!(shown, print_term(&term));
    }
}
