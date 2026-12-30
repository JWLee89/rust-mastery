//! # ex18 — The 2-D grid, done fast: one flat `Vec<u8>`
//!
//! **Difficulty:** ★★★★
//!
//! **Goal:** 2-D grids are everywhere (maps, images, boards, puzzles). The common first version,
//! `Vec<Vec<char>>`, costs one heap allocation per row, 4 bytes per cell (a `char` for an ASCII
//! byte), a double indirection per access, and `HashSet<(usize, usize)>` for "visited". Build a
//! grid that is one contiguous `Vec<u8>` (1 byte per cell, row-major), parsed straight from the
//! input bytes, with a `Vec<bool>`-style visited buffer and a reusable stack for flood fill.
//!
//! ```text
//! input "ab\ncd\n"   cells = [a b c d]   index = y * w + x
//!                    rows are contiguous: walking x is a linear scan (prefetcher heaven)
//! ```
//!
//! **Concepts:** row-major flat storage, parsing without per-line allocation
//! (`split(|&b| b == b'\n')`), `Option`-returning bounds-checked `get` with `checked_sub`,
//! flood fill with an explicit stack (no recursion depth limit), reusing scratch buffers across
//! calls, a 4-neighbour iterator that allocates nothing.
//!
//! **Hints (progressive):**
//! 1. `parse`: iterate `input.split(|&b| b == b'\n')`, strip a trailing `\r`, skip empty lines.
//!    The first row fixes `w`; every row must have the same length (else `Err`).
//!    `extend_from_slice` each row into `cells`.
//! 2. `get(x, y)`: `(x < w && y < h).then(|| cells[y * w + x])`. With `isize` coordinates for
//!    neighbours, convert using `usize::try_from` or `checked_add_signed`.
//! 3. `neighbors(i)`: `[(0, -1), (0, 1), (-1, 0), (1, 0)]` filtered through bounds checks,
//!    returned as `impl Iterator<Item = usize>`.
//! 4. `regions`: keep `seen: Vec<bool>` (len = w*h) and `stack: Vec<usize>` as fields or locals
//!    reused for every region; for each unseen cell, push it, pop until empty, count, push
//!    same-letter unseen neighbours (marking them seen *when pushed*, not when popped).
//!
//! **Run:** `cargo test -p m13-exercises ex18`
//! **Bench:** `cargo test --release -p m13-exercises ex18 -- --ignored --nocapture`

use std::collections::HashSet;

/// A rectangular grid of ASCII bytes stored row-major in one allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid {
    pub w: usize,
    pub h: usize,
    pub cells: Vec<u8>,
}

const DIRS: [(isize, isize); 4] = [(0, -1), (0, 1), (-1, 0), (1, 0)];

impl Grid {
    /// Parse lines of equal length. Accepts `\n` or `\r\n`, ignores empty lines.
    /// Errors with a message if rows have different lengths.
    pub fn parse(input: &[u8]) -> Result<Grid, String> {
        let mut cells = Vec::with_capacity(input.len()); // upper bound: one allocation
        let mut w = None;
        let mut h = 0;
        for line in input.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            if line.is_empty() {
                continue;
            }
            match w {
                None => w = Some(line.len()),
                Some(w) if w != line.len() => {
                    return Err(format!("row {h} has length {}, expected {w}", line.len()));
                }
                Some(_) => {}
            }
            cells.extend_from_slice(line);
            h += 1;
        }
        Ok(Grid {
            w: w.unwrap_or(0),
            h,
            cells,
        })
    }

    pub fn get(&self, x: usize, y: usize) -> Option<u8> {
        (x < self.w && y < self.h).then(|| self.cells[y * self.w + x])
    }

    /// Flat index → (x, y).
    pub fn xy(&self, i: usize) -> (usize, usize) {
        (i % self.w, i / self.w)
    }

    /// In-bounds 4-neighbours of flat index `i` (up, down, left, right order). No allocation.
    pub fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let (x, y) = self.xy(i);
        DIRS.iter().filter_map(move |&(dx, dy)| {
            // checked_add_signed: None on underflow below 0; the `<` checks handle the far edge.
            let nx = x.checked_add_signed(dx).filter(|&nx| nx < self.w)?;
            let ny = y.checked_add_signed(dy).filter(|&ny| ny < self.h)?;
            Some(ny * self.w + nx)
        })
    }

    /// Flat indices of every cell equal to `b`.
    pub fn find_all(&self, b: u8) -> impl Iterator<Item = usize> + '_ {
        // One linear scan over contiguous bytes: no 2-D loop, no row indirection.
        self.cells
            .iter()
            .enumerate()
            .filter_map(move |(i, &c)| (c == b).then_some(i))
    }

    /// Sizes of all 4-connected regions of equal bytes, in order of their first (row-major) cell.
    pub fn regions(&self) -> Vec<usize> {
        let mut seen = vec![false; self.cells.len()];
        let mut stack = Vec::new(); // reused for every region: grows once to the max needed
        let mut sizes = Vec::new();
        for start in 0..self.cells.len() {
            if seen[start] {
                continue;
            }
            let label = self.cells[start];
            seen[start] = true;
            stack.push(start);
            let mut size = 0;
            while let Some(i) = stack.pop() {
                size += 1;
                for n in self.neighbors(i) {
                    // Mark when pushing, so a cell is never on the stack twice.
                    if !seen[n] && self.cells[n] == label {
                        seen[n] = true;
                        stack.push(n);
                    }
                }
            }
            sizes.push(size);
        }
        sizes
    }
}

/// Provided: the "first draft" version: `Vec<Vec<char>>` + `HashSet` + recursion.
pub fn regions_naive(input: &str) -> Vec<usize> {
    let g: Vec<Vec<char>> = input
        .lines()
        .filter(|l| !l.is_empty())
        .map(|l| l.chars().collect())
        .collect();
    fn fill(g: &[Vec<char>], x: usize, y: usize, seen: &mut HashSet<(usize, usize)>) -> usize {
        if !seen.insert((x, y)) {
            return 0;
        }
        let c = g[y][x];
        let mut n = 1;
        let cand = [
            (x, y.wrapping_sub(1)),
            (x, y + 1),
            (x.wrapping_sub(1), y),
            (x + 1, y),
        ];
        for (nx, ny) in cand {
            if ny < g.len() && nx < g[ny].len() && g[ny][nx] == c {
                n += fill(g, nx, ny, seen);
            }
        }
        n
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for y in 0..g.len() {
        for x in 0..g[y].len() {
            if !seen.contains(&(x, y)) {
                out.push(fill(&g, x, y, &mut seen));
            }
        }
    }
    out
}

// Alternative approaches:
// - Pad the grid with a 1-cell border of a sentinel byte (e.g. b'#'): then neighbours are just
//   `i - w, i + w, i - 1, i + 1` with no bounds logic at all in the hot loop.
// - Keep the input's '\n' bytes and use a stride of `w + 1`: parsing becomes zero-copy
//   (`Grid<'a> { bytes: &'a [u8] }`), and the newline column acts as a right-hand sentinel.
// - A `BitSet` (ex13) for `seen` is 8x smaller than `Vec<bool>`, which matters for huge grids.

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "AAAA\nBBCD\nBBCC\nEEEC\n";

    #[test]
    fn parse_basic() {
        let g = Grid::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!((g.w, g.h), (4, 4));
        assert_eq!(&g.cells[..4], b"AAAA");
        assert_eq!(g.get(3, 1), Some(b'D'));
        assert_eq!(g.get(4, 0), None);
        assert_eq!(g.get(0, 4), None);
        assert_eq!(g.xy(6), (2, 1));
    }

    #[test]
    fn parse_crlf_and_trailing_blank_lines() {
        let g = Grid::parse(b"ab\r\ncd\r\n\r\n").unwrap();
        assert_eq!(g, Grid { w: 2, h: 2, cells: b"abcd".to_vec() });
    }

    #[test]
    fn parse_empty() {
        let g = Grid::parse(b"").unwrap();
        assert_eq!((g.w, g.h), (0, 0));
        assert!(g.regions().is_empty());
    }

    #[test]
    fn parse_ragged_is_an_error() {
        let e = Grid::parse(b"abc\nde\n").unwrap_err();
        assert!(e.contains("row 1"), "{e}");
    }

    #[test]
    fn neighbors_order_and_edges() {
        let g = Grid::parse(b"abc\ndef\nghi").unwrap();
        assert_eq!(g.neighbors(4).collect::<Vec<_>>(), vec![1, 7, 3, 5]);
        assert_eq!(g.neighbors(0).collect::<Vec<_>>(), vec![3, 1]);
        assert_eq!(g.neighbors(8).collect::<Vec<_>>(), vec![5, 7]);
        let one = Grid::parse(b"x").unwrap();
        assert_eq!(one.neighbors(0).count(), 0);
    }

    #[test]
    fn find_all_positions() {
        let g = Grid::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(g.find_all(b'C').collect::<Vec<_>>(), vec![6, 10, 11, 15]);
        assert_eq!(g.find_all(b'Z').count(), 0);
    }

    #[test]
    fn regions_match_aoc_2024_day12_example() {
        // Region sizes from the puzzle's first example: A=4, B=4, C=4, D=1, E=3 (in order of first cell).
        let g = Grid::parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(g.regions(), vec![4, 4, 4, 1, 3]);
        assert_eq!(g.regions(), regions_naive(SAMPLE));
    }

    #[test]
    fn regions_same_letter_disconnected() {
        let input = "OOOOO\nOXOXO\nOOOOO\nOXOXO\nOOOOO\n";
        let g = Grid::parse(input.as_bytes()).unwrap();
        let r = g.regions();
        assert_eq!(r, vec![21, 1, 1, 1, 1]);
        assert_eq!(r, regions_naive(input));
        assert_eq!(r.iter().sum::<usize>(), g.w * g.h);
    }

    #[test]
    fn regions_large_single_region_no_stack_overflow() {
        // A solid 300x300 block: recursion depth would be 90,000 in a naive DFS.
        let input = format!("{}\n", "Z".repeat(300)).repeat(300);
        let g = Grid::parse(input.as_bytes()).unwrap();
        assert_eq!(g.regions(), vec![90_000]);
    }

    #[test]
    #[ignore]
    fn bench_grid() {
        use crate::bench_util::{Lcg, bench};
        use std::hint::black_box;
        let mut rng = Lcg(12);
        let mut input = String::new();
        for _ in 0..140 {
            for _ in 0..140 {
                input.push(char::from(b'A' + rng.below(4) as u8));
            }
            input.push('\n');
        }
        bench("ex18 regions_naive (Vec<Vec<char>>)", 20, || regions_naive(black_box(&input)).len());
        bench("ex18 Grid::parse + regions", 20, || {
            Grid::parse(black_box(input.as_bytes())).unwrap().regions().len()
        });
    }
}
