// FIXED. Both warnings pointed at real bugs:
// 1. `v.bump_minor();` computed a new Version and threw it away; `v` never changed, so we
//    released the *old* version. Bind the result.
// 2. `write_changelog(v);` ignored a `Result`, so a failed changelog still "released". `?`
//    propagates it.
// `let _ = ...` would have silenced both warnings and kept both bugs.

#![deny(unused_must_use)]

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    #[must_use = "bump_minor returns a new Version; it does not modify self"]
    pub fn bump_minor(self) -> Version {
        Version {
            minor: self.minor + 1,
            ..self
        }
    }
}

pub fn write_changelog(v: Version) -> Result<(), String> {
    if v.major == 0 && v.minor == 0 {
        return Err("refusing to release 0.0".into());
    }
    Ok(())
}

pub fn release(v: Version) -> Result<Version, String> {
    let next = v.bump_minor();
    write_changelog(next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_bumps() {
        let v = Version { major: 1, minor: 2 };
        assert_eq!(release(v), Ok(Version { major: 1, minor: 3 }));
    }
}
