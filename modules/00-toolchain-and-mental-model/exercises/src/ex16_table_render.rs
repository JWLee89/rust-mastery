//! # ex16 — Render an aligned text table  (★★★)
//!
//! **Goal:** combine runtime-width formatting, iteration and string building into
//! a useful utility (you'll reuse it in the module project).
//!
//! **Spec:**
//! - Column width = max number of **chars** among the header and all cells of that column.
//! - Cells are separated by `" | "`. The separator line uses `-` repeated to each
//!   column's width, joined by `"-+-"`.
//! - A column is **right-aligned** if it has at least one non-empty cell and every
//!   non-empty (non-header) cell parses as `f64`; otherwise left-aligned. The header
//!   follows its column's alignment.
//! - Missing cells (short rows) are treated as `""`; extra cells are ignored.
//! - Trailing whitespace is removed from every line. Lines are joined with `'\n'`,
//!   no trailing newline. No headers → empty string.
//!
//! ```text
//! name  | qty | price
//! ------+-----+------
//! apple |   3 |  1.25
//! kiwi  |  12 |   0.5
//! ```
//!
//! **Concepts:** `{:<w$}` / `{:>w$}`, `chars().count()` vs `len()`, `Vec::get`,
//! `iter().map().max()`, `str::repeat`, `join`, `trim_end`, closures.
//!
//! **Hints:**
//! 1. Compute `widths: Vec<usize>` and `right: Vec<bool>` first, in separate passes.
//! 2. A helper `fn cell(row: &[String], c: usize) -> &str` using `row.get(c)` handles short rows
//!    (use a `fn`, not a closure — closures returning borrowed data hit lifetime trouble).
//! 3. A helper `render_line(&[&str]) -> String` used for the header and each row.
//! 4. `"x".parse::<f64>().is_ok()`.
//!
//! **Run:** `cargo test -p m00-exercises ex16`

/// Renders `headers` + `rows` as an aligned table (see module docs for the spec).
pub fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(cells: &[&str]) -> Vec<String> {
        cells.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn basic_table_with_numeric_columns() {
        let out = render_table(
            &["name", "qty", "price"],
            &[row(&["apple", "3", "1.25"]), row(&["kiwi", "12", "0.5"])],
        );
        let expected = "\
name  | qty | price
------+-----+------
apple |   3 |  1.25
kiwi  |  12 |   0.5";
        assert_eq!(out, expected);
    }

    #[test]
    fn header_wider_than_cells() {
        let out = render_table(&["identifier", "n"], &[row(&["a", "1"])]);
        let expected = "\
identifier | n
-----------+--
a          | 1";
        assert_eq!(out, expected);
    }

    #[test]
    fn trailing_whitespace_trimmed_on_left_aligned_last_column() {
        let out = render_table(&["k", "value"], &[row(&["a", "x"]), row(&["b", "longer"])]);
        for line in out.lines() {
            assert_eq!(line, line.trim_end(), "line has trailing spaces: {line:?}");
        }
        assert!(out.contains("a | x\n"));
    }

    #[test]
    fn missing_cells_are_empty_and_extra_cells_ignored() {
        let out = render_table(&["a", "b"], &[row(&["1"]), row(&["2", "3", "IGNORED"])]);
        let expected = "\
a | b
--+--
1 |
2 | 3";
        assert_eq!(out, expected);
        assert!(!out.contains("IGNORED"));
    }

    #[test]
    fn mixed_column_is_left_aligned() {
        let out = render_table(&["v"], &[row(&["10"]), row(&["n/a"])]);
        assert_eq!(out, "v\n---\n10\nn/a");
    }

    #[test]
    fn unicode_width_counts_chars() {
        let out = render_table(&["word", "x"], &[row(&["café", "1"]), row(&["ab", "2"])]);
        let expected = "\
word | x
-----+--
café | 1
ab   | 2";
        assert_eq!(out, expected);
    }

    #[test]
    fn no_rows() {
        assert_eq!(render_table(&["a", "bb"], &[]), "a | bb\n--+---");
    }

    #[test]
    fn no_headers() {
        assert_eq!(render_table(&[], &[row(&["x"])]), "");
    }
}
