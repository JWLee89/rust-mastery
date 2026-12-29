//! b01 fixed. `size_of::<List>()` would be `4 + size_of::<List>()`, an infinite equation (E0072).
//! A `Box<List>` is one pointer (8 bytes on 64-bit), so the enum gets a finite size: 16 bytes
//! (Box's non-null niche encodes `Nil`, so no separate tag is needed).

pub enum List {
    Cons(i32, Box<List>),
    Nil,
}

pub fn sum(list: &List) -> i32 {
    // Iterative on purpose: a recursive `sum` would use one stack frame per node.
    let mut total = 0;
    let mut cur = list;
    while let List::Cons(v, rest) = cur {
        total += v;
        cur = rest;
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn works() {
        let l = List::Cons(1, Box::new(List::Cons(2, Box::new(List::Nil))));
        assert_eq!(sum(&l), 3);
        assert_eq!(std::mem::size_of::<List>(), 16);
    }
}
