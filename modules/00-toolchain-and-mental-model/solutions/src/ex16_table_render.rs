//! Solution: ex16 — Render an aligned text table.
//!
//! Alternative approaches: write directly into one `String` with
//! `std::fmt::Write` (`write!(out, ...)`) instead of building per-line Strings and
//! joining — fewer allocations. For a module-00 exercise, clarity wins; module 13
//! shows how to measure whether it matters.

/// Is this cell numeric (for alignment purposes)?
fn is_numeric(cell: &str) -> bool {
    cell.parse::<f64>().is_ok()
}

/// Cell `c` of `row`, or `""` if the row is short. `get` returns Option, so short
/// rows can't panic. (This is a `fn`, not a closure: closures can't easily express
/// "the returned &str borrows from the argument" — lifetime elision works for fns.
/// Module 07 explains why.)
fn cell(row: &[String], c: usize) -> &str {
    row.get(c).map_or("", String::as_str)
}

/// Renders `headers` + `rows` as an aligned table (see the exercise for the spec).
pub fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String {
    if headers.is_empty() {
        return String::new();
    }
    let ncols = headers.len();
    // Width = max number of *chars* (not bytes!) — Rust's padding also counts chars.
    let widths: Vec<usize> = (0..ncols)
        .map(|c| {
            rows.iter()
                .map(|r| cell(r, c).chars().count())
                .chain(std::iter::once(headers[c].chars().count()))
                .max()
                .unwrap_or(0) // unreachable: the chain always has the header
        })
        .collect();

    // A column is right-aligned when it has at least one non-empty cell and
    // every non-empty cell is numeric.
    let right: Vec<bool> = (0..ncols)
        .map(|c| {
            // `peekable` lets us ask "is there at least one?" without consuming it.
            let mut non_empty = rows
                .iter()
                .map(|r| cell(r, c))
                .filter(|s| !s.is_empty())
                .peekable();
            non_empty.peek().is_some() && non_empty.all(is_numeric)
        })
        .collect();

    let render_line = |cells: &[&str]| -> String {
        let parts: Vec<String> = cells
            .iter()
            .zip(&widths)
            .zip(&right)
            .map(|((s, &w), &r)| {
                if r {
                    format!("{s:>w$}")
                } else {
                    format!("{s:<w$}")
                }
            })
            .collect();
        // Trailing spaces come from padding the last column; strip them.
        parts.join(" | ").trim_end().to_string()
    };

    let mut lines = Vec::with_capacity(rows.len() + 2);
    lines.push(render_line(headers));
    lines.push(
        widths
            .iter()
            .map(|&w| "-".repeat(w))
            .collect::<Vec<_>>()
            .join("-+-"),
    );
    for row in rows {
        let cells: Vec<&str> = (0..ncols).map(|c| cell(row, c)).collect();
        lines.push(render_line(&cells));
    }
    lines.join("\n")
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
