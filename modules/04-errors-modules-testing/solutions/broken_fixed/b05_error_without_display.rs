// FIXED: `trait Error: Debug + Display`, so Display is required. Messages are
// lowercase with no trailing punctuation, so they compose in chains like
// "failed to read config: empty input".

use std::fmt;

#[derive(Debug)]
pub enum ParseError {
    Empty,
    TooLong { len: usize, max: usize },
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => f.write_str("empty input"),
            ParseError::TooLong { len, max } => {
                write!(f, "input is {len} bytes long, maximum is {max}")
            }
        }
    }
}

impl std::error::Error for ParseError {}
