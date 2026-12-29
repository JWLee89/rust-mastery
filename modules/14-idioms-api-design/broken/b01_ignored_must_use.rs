// Make it compile: a `#[must_use]` value is being silently thrown away.
//
// Run: rustc --edition 2024 --crate-type lib broken/b01_ignored_must_use.rs
// Expected error: "unused return value of `Version::bump_minor` that must be used" and
//                 "unused `Result` that must be used" (escalated from warnings by `deny`).
//
// Many teams put `#![deny(unused_must_use)]` (or `-D warnings` in CI) on their crates, so this is
// exactly the error you'd see in CI. Fix it by *using* the values, not by adding `let _ =`
// everywhere: think about what the author of `release` actually meant.

#![deny(unused_must_use)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    #[must_use = "bump_minor returns a new Version; it does not modify self"]
    pub fn bump_minor(self) -> Version {
        Version { minor: self.minor + 1, ..self }
    }
}

pub fn write_changelog(v: Version) -> Result<(), String> {
    if v.major == 0 && v.minor == 0 {
        return Err("refusing to release 0.0".into());
    }
    Ok(())
}

/// Intended: bump the minor version, write the changelog (propagating failure), return the new version.
pub fn release(v: Version) -> Result<Version, String> {
    v.bump_minor();
    write_changelog(v);
    Ok(v)
}
