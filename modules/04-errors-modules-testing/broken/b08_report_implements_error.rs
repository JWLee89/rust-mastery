// Make it compile: why doesn't `anyhow::Error` implement `std::error::Error`?
//
// Run: rustc --edition 2024 --crate-type lib broken/b08_report_implements_error.rs
// Expected error: E0119 "conflicting implementations of trait `From<Report>` for type `Report`"
// Fix: keep the blanket `From` impl (it's what makes `?` work for every error
//      type). Remove the impl that makes it overlap with core's reflexive
//      `impl<T> From<T> for T`, and explain the trade-off in a comment.

use std::error::Error;
use std::fmt;

pub struct Report(Box<dyn Error + Send + Sync + 'static>);

impl fmt::Debug for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Error for Report {}

impl<E> From<E> for Report
where
    E: Error + Send + Sync + 'static,
{
    fn from(e: E) -> Self {
        Report(Box::new(e))
    }
}
