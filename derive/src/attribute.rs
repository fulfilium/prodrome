//! The reader of one helper attribute, such as `#[literal(...)]` or
//! `#[serde(...)]`, over a table of its options. The table gives each
//! option's word and the places where the option applies. The reader
//! refuses an option that the table does not hold, and an option that does
//! not apply at the place of the item.

use proc_macro2::Span;
use syn::meta::ParseNestedMeta;
use syn::spanned::Spanned;
use syn::{Attribute, Error, Result};

/// The options of one helper attribute.
pub trait Table: Copy + PartialEq + 'static {
    /// The place of an item, which decides the options that apply.
    type Place: Copy;

    /// The name of the attribute, as in `literal` for `#[literal(...)]`.
    const ATTRIBUTE: &'static str;
    /// Every option.
    const ALL: &'static [Self];
    /// The refusal of an option that the table does not hold.
    const UNKNOWN: &'static str;

    /// The word of the option.
    fn word(self) -> &'static str;
    /// The places where the option applies, in words, for a refusal.
    fn applies_to(self) -> &'static str;
    /// The options that apply at `place`.
    fn admits(place: Self::Place) -> &'static [Self];
    /// The place, in words, for a refusal.
    fn place_words(place: Self::Place) -> &'static str;
}

/// Reads each option of the attributes `T::ATTRIBUTE` in `attrs`, at
/// `place`, and gives it to `each` with the span of its word.
///
/// # Errors
///
/// An option that the table does not hold, an option that does not apply
/// at `place`, and the errors of `each`.
pub fn read<T: Table>(
    attrs: &[Attribute],
    place: T::Place,
    mut each: impl FnMut(T, Span, ParseNestedMeta) -> Result<()>,
) -> Result<()> {
    for attr in attrs
        .iter()
        .filter(|attr| attr.path().is_ident(T::ATTRIBUTE))
    {
        attr.parse_nested_meta(|meta| {
            let key = T::ALL
                .iter()
                .copied()
                .find(|key| meta.path.is_ident(key.word()))
                .ok_or_else(|| meta.error(T::UNKNOWN))?;
            if !T::admits(place).contains(&key) {
                return Err(meta.error(format!(
                    "`{}` does not apply to {}; it applies to {}",
                    key.word(),
                    T::place_words(place),
                    key.applies_to()
                )));
            }
            let span = meta.path.span();
            each(key, span, meta)
        })?;
    }
    Ok(())
}

/// Sets `slot` to `value`, and refuses an option that `word` names twice.
///
/// # Errors
///
/// A slot that holds a value already.
pub fn set<V>(slot: &mut Option<V>, value: V, word: &str, span: Span) -> Result<()> {
    if slot.is_some() {
        return Err(Error::new(span, format!("`{word}` is given twice")));
    }
    *slot = Some(value);
    Ok(())
}
