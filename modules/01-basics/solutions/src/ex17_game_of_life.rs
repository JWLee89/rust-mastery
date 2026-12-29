//! # Exercise 17 — Game of Life on a torus, with fixed-size 2-D arrays (★★★)
//!
//! **Goal:** combine nested arrays, index arithmetic without underflow, `match` on tuples and
//! by-value array semantics into a complete little simulation.
//!
//! Rules (Conway's B3/S23): a live cell with 2 or 3 live neighbours survives; a dead cell with
//! exactly 3 live neighbours becomes alive; everything else is dead. The grid wraps around at
//! the edges (a torus): the left neighbour of column 0 is column `W - 1`.
//!
//! **Concepts:** `[[bool; W]; H]`, `usize` underflow (`0 - 1` panics in debug!), wrap-around
//! with `(i + N - 1) % N`, `match (alive, n)`, returning a new array (double buffering).
//!
//! **Hints (progressive):**
//! 1. Never compute `r - 1` on a `usize` that might be 0. Use `(r + H - 1) % H`.
//! 2. Loop over `dr in [H - 1, 0, 1]` and `dc in [W - 1, 0, 1]`, skip `(0, 0)`, and index
//!    `[(r + dr) % H][(c + dc) % W]`.
//! 3. `step` must not mutate the input: every cell's next state depends on the *old* grid.
//!    Build a fresh `[[false; W]; H]` and fill it.
//!
//! **Run:** `cargo test -p m01-exercises ex17`

/// Number of live neighbours of `(r, c)` on a wrapping grid (0..=8).
/// Assumes `W >= 3` and `H >= 3` so the 8 neighbours are distinct cells.
pub fn live_neighbours<const W: usize, const H: usize>(
    grid: &[[bool; W]; H],
    r: usize,
    c: usize,
) -> u8 {
    let mut count = 0;
    // Adding N-1 then taking % N is "minus one, modulo N" without ever going negative.
    for dr in [H - 1, 0, 1] {
        for dc in [W - 1, 0, 1] {
            if dr == 0 && dc == 0 {
                continue;
            }
            // `u8::from(bool)` is 0/1: branch-free counting.
            count += u8::from(grid[(r + dr) % H][(c + dc) % W]);
        }
    }
    count
}

/// Compute the next generation.
pub fn step<const W: usize, const H: usize>(grid: &[[bool; W]; H]) -> [[bool; W]; H] {
    let mut next = [[false; W]; H];
    for (r, row) in next.iter_mut().enumerate() {
        for (c, cell) in row.iter_mut().enumerate() {
            let alive = grid[r][c];
            // The rules as a pattern on (state, neighbours). `matches!(x, pat)` expands to
            // `match x { pat => true, _ => false }`.
            *cell = matches!(
                (alive, live_neighbours(grid, r, c)),
                (true, 2 | 3) | (false, 3)
            );
        }
    }
    next
}

/// Run `generations` steps and return the final grid.
pub fn run<const W: usize, const H: usize>(
    grid: [[bool; W]; H],
    generations: u32,
) -> [[bool; W]; H] {
    // The array is Copy, so `grid` is our own copy; shadow it as mutable and replace it each
    // generation. For big grids, prefer two buffers swapped with `std::mem::swap` to avoid
    // copying W*H bytes per step.
    let mut grid = grid;
    for _ in 0..generations {
        grid = step(&grid);
    }
    grid
}

/// Number of live cells.
pub fn population<const W: usize, const H: usize>(grid: &[[bool; W]; H]) -> usize {
    let mut n = 0;
    for row in grid {
        for &cell in row {
            n += usize::from(cell);
        }
    }
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parse a picture like ".#.\n..#" into a grid. Test helper (provided).
    fn grid<const W: usize, const H: usize>(rows: [&str; H]) -> [[bool; W]; H] {
        let mut g = [[false; W]; H];
        for (r, line) in rows.iter().enumerate() {
            assert_eq!(line.len(), W, "row {r} has wrong width");
            for (c, b) in line.bytes().enumerate() {
                g[r][c] = b == b'#';
            }
        }
        g
    }

    #[test]
    fn ex17_neighbours_interior() {
        let g: [[bool; 5]; 5] = grid([".....", ".###.", ".#.#.", ".###.", "....."]);
        assert_eq!(live_neighbours(&g, 2, 2), 8);
        assert_eq!(live_neighbours(&g, 1, 1), 2);
        assert_eq!(live_neighbours(&g, 0, 0), 1);
    }

    #[test]
    fn ex17_neighbours_wrap_around_corners() {
        let g: [[bool; 4]; 4] = grid(["#..#", "....", "....", "#..#"]);
        // All four corners are mutual neighbours on a torus.
        assert_eq!(live_neighbours(&g, 0, 0), 3);
        assert_eq!(live_neighbours(&g, 3, 3), 3);
        assert_eq!(live_neighbours(&g, 1, 1), 1);
    }

    #[test]
    fn ex17_block_is_still_life() {
        let g: [[bool; 4]; 4] = grid(["....", ".##.", ".##.", "...."]);
        assert_eq!(step(&g), g);
    }

    #[test]
    fn ex17_blinker_oscillates() {
        let horizontal: [[bool; 5]; 5] = grid([".....", ".....", ".###.", ".....", "....."]);
        let vertical: [[bool; 5]; 5] = grid([".....", "..#..", "..#..", "..#..", "....."]);
        assert_eq!(step(&horizontal), vertical);
        assert_eq!(step(&vertical), horizontal);
        assert_eq!(run(horizontal, 100), horizontal);
    }

    #[test]
    fn ex17_step_does_not_mutate_input() {
        let g: [[bool; 5]; 5] = grid([".....", ".....", ".###.", ".....", "....."]);
        let copy = g;
        let _ = step(&g);
        assert_eq!(g, copy);
    }

    #[test]
    fn ex17_glider_travels_and_wraps() {
        let g: [[bool; 6]; 6] = grid([".#....", "..#...", "###...", "......", "......", "......"]);
        assert_eq!(population(&g), 5);
        // A glider moves one cell diagonally every 4 generations; on a 6x6 torus it returns
        // to its starting position after 24 generations.
        let moved = run(g, 4);
        let expected: [[bool; 6]; 6] =
            grid(["......", "..#...", "...#..", ".###..", "......", "......"]);
        assert_eq!(moved, expected);
        assert_eq!(run(g, 24), g);
        assert_eq!(population(&run(g, 13)), 5);
    }

    #[test]
    fn ex17_run_zero_generations_is_identity() {
        let g: [[bool; 3]; 3] = grid(["#.#", ".#.", "#.#"]);
        assert_eq!(run(g, 0), g);
    }
}
