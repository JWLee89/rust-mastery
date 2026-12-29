// FIXED. `-> impl Iterator` is still ONE concrete type, picked by the function body; the two
// branches produced `Filter<Iter, {closure}>` and `Rev<Iter>`. Three fixes:

/// (1) Box it: simplest, costs one allocation + dynamic dispatch per `next()`.
/// The `+ '_` is needed: the boxed iterator borrows `v`, and `Box<dyn Trait>` defaults to
/// `'static` otherwise.
pub fn evens_or_reversed_boxed(v: &[u32], evens: bool) -> Box<dyn Iterator<Item = &u32> + '_> {
    if evens {
        Box::new(v.iter().filter(|x| *x % 2 == 0))
    } else {
        Box::new(v.iter().rev())
    }
}

/// (2) An Either-style enum: zero allocation, one branch per `next()`.
/// (The `either` crate provides this as `Either<L, R>`, which implements `Iterator`.)
pub enum Either<L, R> {
    Left(L),
    Right(R),
}

impl<T, L: Iterator<Item = T>, R: Iterator<Item = T>> Iterator for Either<L, R> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        match self {
            Either::Left(l) => l.next(),
            Either::Right(r) => r.next(),
        }
    }
}

pub fn evens_or_reversed(v: &[u32], evens: bool) -> impl Iterator<Item = &u32> {
    if evens {
        Either::Left(v.iter().filter(|x| *x % 2 == 0))
    } else {
        Either::Right(v.iter().rev())
    }
}

/// (3) The `Option` + `flatten` trick: `Option<I>` is `IntoIterator`, so chaining two optional
/// iterators gives one concrete type with no allocation and no custom enum.
pub fn evens_or_reversed_opt(v: &[u32], evens: bool) -> impl Iterator<Item = &u32> {
    let (a, b) = if evens {
        (Some(v.iter().filter(|x| *x % 2 == 0)), None)
    } else {
        (None, Some(v.iter().rev()))
    };
    a.into_iter().flatten().chain(b.into_iter().flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_three_agree() {
        let v = [1, 2, 3, 4];
        for evens in [true, false] {
            let a: Vec<_> = evens_or_reversed(&v, evens).collect();
            let b: Vec<_> = evens_or_reversed_boxed(&v, evens).collect();
            let c: Vec<_> = evens_or_reversed_opt(&v, evens).collect();
            assert_eq!(a, b);
            assert_eq!(a, c);
        }
        assert_eq!(
            evens_or_reversed(&v, true).copied().collect::<Vec<_>>(),
            [2, 4]
        );
        assert_eq!(
            evens_or_reversed(&v, false).copied().collect::<Vec<_>>(),
            [4, 3, 2, 1]
        );
    }
}
