//! The reads of the types of the standard library, as serde reads them from
//! JSON.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{BuildHasher, Hash};

use crate::at::{At, Number};
use crate::refused::{Problem, Refused, Shape, Step};
use crate::FromJson;

impl FromJson for bool {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.boolean()
    }
}

impl FromJson for String {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.str().map(str::to_owned)
    }
}

impl FromJson for char {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let mut chars = at.str()?.chars();
        match (chars.next(), chars.next()) {
            (Some(one), None) => Ok(one),
            _ => Err(at.expected(Shape::Char)),
        }
    }
}

impl FromJson for () {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.null()
    }
}

/// An integer of a text: a number without a fraction or an exponent.
enum Integer {
    Unsigned(u64),
    Negative(i64),
}

fn integer(at: At<'_>) -> Result<Integer, Refused> {
    match at.number()? {
        Number::Unsigned(n) => Ok(Integer::Unsigned(n)),
        Number::Negative(n) => Ok(Integer::Negative(n)),
        Number::Float(_) => Err(at.expected(Shape::Integer)),
    }
}

/// `FromJson` for each integer type: an integer of the text in the range of
/// the type.
macro_rules! integers {
    ($($ty:ty),*) => {$(
        impl FromJson for $ty {
            fn read(at: At<'_>) -> Result<Self, Refused> {
                match integer(at)? {
                    Integer::Unsigned(n) => <$ty>::try_from(n).ok(),
                    Integer::Negative(n) => <$ty>::try_from(n).ok(),
                }
                .ok_or_else(|| Refused::new(Problem::Range(stringify!($ty))))
            }
        }
    )*};
}

integers!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

// serde converts each number to a float by `as`, which rounds to the
// nearest float.
#[allow(clippy::cast_precision_loss)]
impl FromJson for f64 {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Ok(match at.number()? {
            Number::Unsigned(n) => n as f64,
            Number::Negative(n) => n as f64,
            Number::Float(x) => x,
        })
    }
}

#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
impl FromJson for f32 {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Ok(match at.number()? {
            Number::Unsigned(n) => n as f32,
            Number::Negative(n) => n as f32,
            Number::Float(x) => x as f32,
        })
    }
}

impl<T: FromJson> FromJson for Option<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.present().map(T::read).transpose()
    }
}

impl<T: FromJson> FromJson for Box<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        T::read(at).map(Box::new)
    }
}

/// The items of an array, each read as `T`. The other collections of items
/// read by this one loop, which costs less code for each `T` than a
/// `collect` over an iterator of results.
impl<T: FromJson> FromJson for Vec<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let array = at.array()?;
        let mut items = Vec::with_capacity(array.len());
        for (index, item) in array.items().enumerate() {
            items.push(item.item(index)?);
        }
        Ok(items)
    }
}

impl<T: FromJson + Ord> FromJson for BTreeSet<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Vec::read(at).map(BTreeSet::from_iter)
    }
}

impl<T: FromJson + Eq + Hash, S: BuildHasher + Default> FromJson for HashSet<T, S> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Vec::read(at).map(HashSet::from_iter)
    }
}

impl<T: FromJson, const N: usize> FromJson for [T; N] {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        <[T; N]>::try_from(Vec::read(at)?).map_err(|items| {
            Refused::new(Problem::Length {
                expected: N,
                found: items.len(),
            })
        })
    }
}

impl<V: FromJson> FromJson for BTreeMap<String, V> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        entries(at)
    }
}

impl<V: FromJson, S: BuildHasher + Default> FromJson for HashMap<String, V, S> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        entries(at)
    }
}

/// The members of an object, each value read as `V`, in a map. Where a key
/// is given twice, the map holds the last value, as serde's maps do.
fn entries<V: FromJson, C: FromIterator<(String, V)>>(at: At<'_>) -> Result<C, Refused> {
    at.object()?
        .members()
        .map(|(key, value)| {
            let key = key.str()?;
            V::read(value)
                .map(|value| (key.to_owned(), value))
                .map_err(|refused| refused.within(Step::Key(key.to_owned())))
        })
        .collect()
}

/// `FromJson` for a tuple: an array of exactly its items.
macro_rules! tuples {
    ($(($($ty:ident $item:ident $index:tt),+))*) => {$(
        impl<$($ty: FromJson),+> FromJson for ($($ty,)+) {
            fn read(at: At<'_>) -> Result<Self, Refused> {
                let [$($item),+] = at.array()?.exact()?;
                Ok(($($item.item($index)?,)+))
            }
        }
    )*};
}

tuples! {
    (A a 0)
    (A a 0, B b 1)
    (A a 0, B b 1, C c 2)
    (A a 0, B b 1, C c 2, D d 3)
}
