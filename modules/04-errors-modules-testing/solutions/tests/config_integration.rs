//! Integration tests for `ex09_config_parser`.
//!
//! This file is compiled as a separate crate that depends on the library, so
//! it can only use the library's **public** API — exactly like a downstream
//! user. Private helpers (e.g. `unquote`) are invisible here.
//!
//! Run only this file: `cargo test -p m04-solutions --test config_integration`

mod common;

use std::error::Error;
use std::io;

use common::{TempFile, chain_messages, fixture};
use m04_solutions::ex09_config_parser::{Config, ConfigError, LoadError, ServerConfig};

#[test]
fn loads_fixture_file() -> Result<(), Box<dyn Error>> {
    // Tests may return Result: `?` replaces unwrap, and an Err fails the test
    // printing its Debug representation.
    let cfg = Config::load_file(fixture("server.ini"))?;
    assert_eq!(cfg.get("server", "host"), Some("example.com"));
    assert_eq!(cfg.get("server", "name"), Some("my server"));
    assert_eq!(cfg.get("paths", "root"), Some("/var/www"));
    assert_eq!(cfg.sections().collect::<Vec<_>>(), ["paths", "server"]);
    Ok(())
}

#[test]
fn typed_server_config_from_file() -> Result<(), Box<dyn Error>> {
    let cfg = Config::load_file(fixture("server.ini"))?;
    let server = ServerConfig::from_config(&cfg)?;
    assert_eq!(
        server,
        ServerConfig {
            host: "example.com".into(),
            port: 8080,
            workers: 4,
            debug: true
        }
    );
    Ok(())
}

#[test]
fn missing_file_is_io_error_with_path() {
    let path = fixture("does-not-exist.ini");
    let err = Config::load_file(&path).unwrap_err();
    match &err {
        LoadError::Io { path: p, source } => {
            assert_eq!(p, &path);
            assert_eq!(source.kind(), io::ErrorKind::NotFound);
        }
        other => panic!("expected LoadError::Io, got {other:?}"),
    }
    let msgs = chain_messages(&err);
    assert_eq!(msgs.len(), 2);
    assert!(msgs[0].starts_with("failed to read config file '"));
    assert!(msgs[0].ends_with("does-not-exist.ini'"));
}

#[test]
fn parse_error_carries_path_and_line() {
    let err = Config::load_file(fixture("duplicate_key.ini")).unwrap_err();
    let LoadError::Parse { source, .. } = &err else {
        panic!("expected LoadError::Parse, got {err:?}");
    };
    assert_eq!(source.line(), Some(5));
    assert!(matches!(
        source,
        ConfigError::DuplicateKey { first_line: 2, .. }
    ));
    assert_eq!(
        chain_messages(&err)[1],
        "line 5: duplicate key 'host' in section [server] (first defined on line 2)"
    );
}

#[test]
fn temp_file_roundtrip_and_invalid_value_chain() -> Result<(), Box<dyn Error>> {
    let file = TempFile::with_contents("[server]\nhost = h\nport = 99999\n");
    let cfg = Config::load_file(file.path())?;
    let err = ServerConfig::from_config(&cfg).unwrap_err();
    assert_eq!(
        chain_messages(&err),
        [
            "invalid value \"99999\" for 'port' in section [server]",
            "number too large to fit in target type",
        ]
    );
    Ok(())
}

#[test]
fn errors_are_send_sync_static() {
    // Errors that are Send + Sync + 'static can be boxed into
    // `Box<dyn Error + Send + Sync>`, sent across threads, and downcast.
    fn assert_good_error<E: Error + Send + Sync + 'static>() {}
    assert_good_error::<ConfigError>();
    assert_good_error::<LoadError>();
}
