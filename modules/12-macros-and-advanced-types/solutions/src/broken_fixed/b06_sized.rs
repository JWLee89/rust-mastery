//! b06 — E0277: the size for values of type `str` cannot be known at compilation time.
//!
//! **Why it fails:** every generic parameter has an implicit `T: Sized` bound. Passing `&str`
//! where `&T` is expected makes `T = str`, a dynamically sized type (DST), which violates the
//! hidden bound.
//!
//! **Fix:** opt out with `T: ?Sized`. That is fine here because `T` is only ever used behind a
//! reference (`&T` is a fat pointer for DSTs: data pointer + length). `?Sized` is the idiomatic
//! bound for "anything I only borrow", e.g. `fn f<T: AsRef<str> + ?Sized>(t: &T)`.

use std::fmt::Display;

pub fn shout<T: Display + ?Sized>(t: &T) -> String {
    format!("{t}!")
}

pub fn demo() -> String {
    let s: &str = "hi";
    shout(s)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shouts_str_and_sized() {
        assert_eq!(super::demo(), "hi!");
        assert_eq!(super::shout(&5), "5!");
    }
}
