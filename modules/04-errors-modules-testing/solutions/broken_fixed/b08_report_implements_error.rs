// FIXED: remove `impl Error for Report`.
//
// Why it conflicted: core has `impl<T> From<T> for T`. If `Report: Error +
// Send + Sync + 'static`, then our blanket impl also provides
// `From<Report> for Report` — two impls of the same trait for the same type,
// which coherence forbids (E0119). Negative reasoning / specialization that
// could resolve this is not available on stable.
//
// The trade-off (exactly anyhow's choice): `Report` can absorb *any* error via
// `?`, but it can't itself be used where `E: Error` is required. anyhow
// bridges the gap with `Deref<Target = dyn Error + Send + Sync>`,
// `AsRef<dyn Error>`, and `From<anyhow::Error> for Box<dyn Error + Send + Sync>`.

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

impl<E> From<E> for Report
where
    E: Error + Send + Sync + 'static,
{
    fn from(e: E) -> Self {
        Report(Box::new(e))
    }
}

// Bridge: borrow the inner error as a trait object when an API wants one.
impl AsRef<dyn Error + Send + Sync> for Report {
    fn as_ref(&self) -> &(dyn Error + Send + Sync + 'static) {
        &*self.0
    }
}
