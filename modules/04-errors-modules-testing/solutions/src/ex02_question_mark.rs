//! # ex02 — The `?` operator, by hand and by sugar (★)
//!
//! **Goal:** use `?` on both `Result` and `Option`, and write one function in
//! its fully desugared form to prove you know what `?` expands to.
//!
//! **Concepts:** `?` on `Result` and `Option`, `ok_or`/`ok_or_else`,
//! `map_err`, `From::from` in the error path, `Result: FromIterator`/`Sum`.
//!
//! **Hints (progressive):**
//! 1. `?` on `Option` only works inside a function returning `Option` (and the
//!    same for `Result`). Convert between them with `.ok_or(..)` / `.ok()`.
//! 2. `Iterator<Item = Result<i64, E>>` can be `.sum::<Result<i64, E>>()`'d.
//! 3. `parse_point`: `strip_prefix('(')`, `strip_suffix(')')`, `split_once(',')`.
//! 4. Desugared `?` is: `match expr { Ok(v) => v, Err(e) => return Err(From::from(e)) }`.
//!
//! **Run:** `cargo test -p m04-exercises ex02`

use std::num::ParseIntError;

/// Sum a comma-separated line of integers, e.g. `"1, 2,3"` -> `6`.
/// Whitespace around numbers is ignored. An empty line is an error
/// (it's a single empty field).
///
/// # Errors
/// The first `ParseIntError` encountered.
pub fn sum_csv_line(line: &str) -> Result<i64, ParseIntError> {
    // Why: `Result<T, E>` implements `Sum<Result<T, E>>`, short-circuiting on
    // the first `Err` — no explicit loop, no intermediate Vec.
    line.split(',')
        .map(|field| field.trim().parse::<i64>())
        .sum()
}

/// The middle initial of a three-part name: `"John Ronald Tolkien"` -> `'R'`.
/// Returns `None` unless there are exactly three whitespace-separated parts.
pub fn middle_initial(full_name: &str) -> Option<char> {
    let mut parts = full_name.split_whitespace();
    let _first = parts.next()?;
    let middle = parts.next()?;
    let _last = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    // `chars().next()` on a non-empty part is always `Some`, but `?` costs
    // nothing and avoids an unwrap.
    middle.chars().next()
}

/// Parse `"(x, y)"` into a tuple. Whitespace inside is allowed.
///
/// # Errors
/// * `"missing '('"`, `"missing ')'"`, `"missing ','"` for shape errors
/// * `"bad x: <ParseIntError>"` / `"bad y: <ParseIntError>"` for numbers
pub fn parse_point(s: &str) -> Result<(i32, i32), String> {
    let s = s.trim();
    // Why `ok_or`: turns "absence" (`Option`) into a typed failure so `?` can
    // propagate it from a `Result`-returning fn. With a constant `&str`,
    // `ok_or` is fine; for `format!` messages use `ok_or_else` (lazy).
    let inner = s.strip_prefix('(').ok_or("missing '('")?;
    let inner = inner.strip_suffix(')').ok_or("missing ')'")?;
    let (x, y) = inner.split_once(',').ok_or("missing ','")?;
    // `?` calls `From::from(&str) -> String` above for us: `String: From<&str>`.
    let x = x.trim().parse().map_err(|e| format!("bad x: {e}"))?;
    let y = y.trim().parse().map_err(|e| format!("bad y: {e}"))?;
    Ok((x, y))
}

/// Error type used by [`add_desugared`]: wraps a `ParseIntError`.
#[derive(Debug, PartialEq, Eq)]
pub struct AddError(pub ParseIntError);

impl From<ParseIntError> for AddError {
    fn from(e: ParseIntError) -> Self {
        AddError(e)
    }
}

/// Parse two integers and add them — **without using `?`**. Write out the
/// `match` that `?` desugars to, including the `From::from` conversion.
///
/// # Errors
/// `AddError` wrapping the first parse failure.
pub fn add_desugared(a: &str, b: &str) -> Result<i32, AddError> {
    // This is (morally) what `let a: i32 = a.parse()?;` expands to. The real
    // expansion goes through `Try::branch` and `FromResidual::from_residual`,
    // which for `Result` boils down to exactly this.
    let a: i32 = match a.parse::<i32>() {
        Ok(v) => v,
        Err(e) => return Err(From::from(e)),
    };
    let b: i32 = match b.parse::<i32>() {
        Ok(v) => v,
        Err(e) => return Err(From::from(e)),
    };
    Ok(a + b)
}

/// The first even number in `xs`, doubled, or `None`. Use `?` on `Option`.
pub fn first_even_doubled(xs: &[i32]) -> Option<i32> {
    let first_even = xs.iter().find(|x| *x % 2 == 0)?;
    // `checked_mul` returns Option too: overflow becomes `None`, not a panic.
    first_even.checked_mul(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sum_csv_basic() {
        assert_eq!(sum_csv_line("1,2,3"), Ok(6));
        assert_eq!(sum_csv_line(" 10 , -4 ,0"), Ok(6));
        assert_eq!(sum_csv_line("42"), Ok(42));
    }

    #[test]
    fn sum_csv_errors() {
        let err = sum_csv_line("1,x,3").unwrap_err();
        assert_eq!(err.to_string(), "invalid digit found in string");
        let err = sum_csv_line("").unwrap_err();
        assert_eq!(err.to_string(), "cannot parse integer from empty string");
        assert!(sum_csv_line("1,,2").is_err());
    }

    #[test]
    fn middle_initial_cases() {
        assert_eq!(middle_initial("John Ronald Tolkien"), Some('R'));
        assert_eq!(middle_initial("  ada   king  lovelace "), Some('k'));
        assert_eq!(middle_initial("Émile Édouard Zola"), Some('É'));
        assert_eq!(middle_initial("Grace Hopper"), None);
        assert_eq!(middle_initial("A B C D"), None);
        assert_eq!(middle_initial(""), None);
    }

    #[test]
    fn parse_point_ok() {
        assert_eq!(parse_point("(3, -4)"), Ok((3, -4)));
        assert_eq!(parse_point("  (0,0) "), Ok((0, 0)));
        assert_eq!(parse_point("( 10 ,20 )"), Ok((10, 20)));
    }

    #[test]
    fn parse_point_shape_errors() {
        assert_eq!(parse_point("3, 4)"), Err("missing '('".to_string()));
        assert_eq!(parse_point("(3, 4"), Err("missing ')'".to_string()));
        assert_eq!(parse_point("(3 4)"), Err("missing ','".to_string()));
    }

    #[test]
    fn parse_point_number_errors() {
        assert_eq!(
            parse_point("(a, 4)"),
            Err("bad x: invalid digit found in string".to_string())
        );
        assert_eq!(
            parse_point("(1, )"),
            Err("bad y: cannot parse integer from empty string".to_string())
        );
    }

    #[test]
    fn add_desugared_ok_and_err() {
        assert_eq!(add_desugared("2", "40"), Ok(42));
        let expected = "z".parse::<i32>().unwrap_err();
        assert_eq!(add_desugared("z", "1"), Err(AddError(expected.clone())));
        assert_eq!(add_desugared("1", "z"), Err(AddError(expected)));
    }

    #[test]
    fn first_even_doubled_cases() {
        assert_eq!(first_even_doubled(&[1, 3, 4, 6]), Some(8));
        assert_eq!(first_even_doubled(&[1, 3, 5]), None);
        assert_eq!(first_even_doubled(&[]), None);
        assert_eq!(first_even_doubled(&[-2]), Some(-4));
        // overflow must not panic
        assert_eq!(first_even_doubled(&[i32::MAX - 1]), None);
    }
}
