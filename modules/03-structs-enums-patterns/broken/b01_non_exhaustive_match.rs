//! b01 — E0004: non-exhaustive patterns
//! A new variant (`Refunded`) was added to the enum. Make it compile by handling
//! it properly — do NOT add a `_ => ...` catch-all (why not? see README, "Wildcards").
//! Run: rustc --edition 2024 --crate-type lib broken/b01_non_exhaustive_match.rs
//! Hint: read the error: it names exactly which variant is missing.

pub enum Payment {
    Pending,
    Paid { cents: u64 },
    Failed { reason: String },
    Refunded { cents: u64 },
}

pub fn label(p: &Payment) -> String {
    match p {
        Payment::Pending => "pending".to_string(),
        Payment::Paid { cents } => format!("paid {cents}c"),
        Payment::Failed { reason } => format!("failed: {reason}"),
    }
}
