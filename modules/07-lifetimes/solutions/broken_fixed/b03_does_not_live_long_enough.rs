//! b03 fixed. `longest` says "the result is valid only while BOTH inputs are". `b` died at the
//! end of the inner block, so `result` could not be used after it. Fix: move `b` out so it lives
//! as long as the use of `result` (the other fix: print inside the inner block).

pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str {
    if a.len() >= b.len() { a } else { b }
}

pub fn main_like() -> String {
    let a = String::from("a fairly long string");
    let b = String::from("xyz");
    let result = longest(&a, &b);
    result.to_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn works() {
        assert_eq!(super::main_like(), "a fairly long string");
    }
}
