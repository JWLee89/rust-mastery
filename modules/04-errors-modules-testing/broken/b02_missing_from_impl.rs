// Make it compile: `?` converts the error with `From::from`, so the target
// error type must implement `From<SourceError>`.
//
// Run: rustc --edition 2024 --crate-type lib broken/b02_missing_from_impl.rs
// Expected error: E0277 "`?` couldn't convert the error to `ConfigError`"
// Fix: add the missing `From` impl (do not use map_err at the call site).

use std::num::ParseIntError;

#[derive(Debug)]
pub enum ConfigError {
    Missing(&'static str),
    BadPort(ParseIntError),
}

pub fn port(value: Option<&str>) -> Result<u16, ConfigError> {
    let raw = value.ok_or(ConfigError::Missing("port"))?;
    let port = raw.parse::<u16>()?;
    Ok(port)
}
