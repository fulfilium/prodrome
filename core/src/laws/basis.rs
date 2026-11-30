//! Law 122 on a fold: what the fold keeps for each entity, the basis that an
//! append reads, equals the basis read fresh from the entity's stream.

use crate::fold::{read, Product};
use crate::laws::Broken;
use crate::policy::Everything;
use crate::registers::{heads, Folded};
use crate::schema::Schema;

/// Checks every entity of `folded`: the heads that the fold keeps are
/// [`heads`] of the entity's stream, and each inflationary register of the
/// kept product reads the values that the product of every write reads.
///
/// [`Product::climbed`] compares the values. Each of the two readings is an
/// antichain of values, so two readings whose values each stand at or below
/// a value of the other read the same values.
///
/// # Errors
///
/// Law 122, with the entity and what differs.
pub fn fresh<E: Schema>(folded: &Folded<E>) -> Result<(), Broken> {
    for (genesis, prodrome) in folded.prodromes() {
        for (key, stream) in prodrome {
            let kept = folded.kept_heads(genesis, key);
            let plain = heads(stream);
            if kept != plain {
                return Err(Broken::of(
                    122,
                    format!("the fold keeps the heads {kept:?} of {key:?}, and its stream's are {plain:?}"),
                ));
            }
            let kept = folded.kept_product(genesis, key);
            let every = read(stream, None, &Everything);
            kept.climbed(&every)
                .and_then(|()| every.climbed(&kept))
                .map_err(|why| {
                    Broken::of(
                        122,
                        format!(
                            "the kept product of {key:?} reads other values than its stream's: {why}"
                        ),
                    )
                })?;
        }
    }
    Ok(())
}
