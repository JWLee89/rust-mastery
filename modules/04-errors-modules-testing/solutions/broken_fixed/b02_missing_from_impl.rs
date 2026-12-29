// FIXED: `?` calls `From::from(err)` on the error path. Providing
// `From<ParseIntError> for ConfigError` lets `?` convert automatically.

use std::num::ParseIntError;

#[derive(Debug)]
pub enum ConfigError {
    Missing(&'static str),
    BadPort(ParseIntError),
}

impl From<ParseIntError> for ConfigError {
    fn from(e: ParseIntError) -> Self {
        ConfigError::BadPort(e)
    }
}

pub fn port(value: Option<&str>) -> Result<u16, ConfigError> {
    let raw = value.ok_or(ConfigError::Missing("port"))?;
    let port = raw.parse::<u16>()?;
    Ok(port)
}
