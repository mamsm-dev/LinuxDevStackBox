//! Pure helpers for the PostgreSQL integration: identifier/literal quoting,
//! name validation, config rendering and parsing. No GUI or crate-internal
//! dependencies, so the logic is unit-testable on its own.

pub const DEFAULT_PORT: u16 = 5432;
pub const SUPERUSER: &str = "postgres";
pub const PROTECTED_DATABASES: &[&str] = &["postgres", "template0", "template1"];

/// Quote an SQL identifier (`"name"`), doubling embedded double quotes.
pub fn quote_ident(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Quote a string literal. Relies on `standard_conforming_strings = on`
/// (the PostgreSQL default, and forced by `psql_prelude`), so a backslash is
/// an ordinary character and only single quotes need doubling. NUL bytes are
/// rejected by `validate_secret`.
pub fn quote_literal(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

/// Statements sent before every query so quoting rules are deterministic.
pub fn psql_prelude() -> &'static str {
    "SET standard_conforming_strings = on;\nSET client_min_messages = warning;\n"
}

fn is_ident_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '$'
}

/// Database names: 1..=63 bytes, ASCII letters/digits/`_`/`-`/`$`, not starting with `-`.
pub fn validate_database_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Database name is required".into());
    }
    if name.len() > 63 {
        return Err("Database name is too long (PostgreSQL allows 63 characters)".into());
    }
    if name.starts_with('-') || !name.chars().all(is_ident_char) {
        return Err("Database names may only contain letters, digits, '_' and '-'".into());
    }
    Ok(name.to_string())
}

/// Role names follow the same rules as database names.
pub fn validate_role_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("Role name is required".into());
    }
    if name.len() > 63 {
        return Err("Role name is too long (PostgreSQL allows 63 characters)".into());
    }
    if name.starts_with('-') || !name.chars().all(is_ident_char) {
        return Err("Role names may only contain letters, digits, '_' and '-'".into());
    }
    Ok(name.to_string())
}

pub fn validate_secret(password: &str) -> Result<(), String> {
    if password.contains('\0') {
        return Err("Password contains an invalid character".into());
    }
    if password.len() > 1024 {
        return Err("Password is too long".into());
    }
    Ok(())
}

pub fn ensure_user_database(name: &str) -> Result<(), String> {
    let lowered = name.trim().to_ascii_lowercase();
    if PROTECTED_DATABASES.contains(&lowered.as_str()) {
        return Err("System databases are protected from this operation.".into());
    }
    Ok(())
}

pub fn ensure_deletable_role(name: &str) -> Result<(), String> {
    let lowered = name.trim().to_ascii_lowercase();
    if lowered == SUPERUSER || lowered.starts_with("pg_") {
        return Err("The administrative and PostgreSQL system roles cannot be deleted.".into());
    }
    Ok(())
}

/// Parse `postgres (PostgreSQL) 16.4 (Debian 16.4-1)` into `16.4`.
pub fn parse_version(output: &str) -> Option<String> {
    let line = output.lines().next()?;
    let after = line.split(')').nth(1).unwrap_or(line);
    let token = after.split_whitespace().next()?;
    let token = token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.');
    if token.chars().next()?.is_ascii_digit() {
        Some(token.to_string())
    } else {
        None
    }
}

/// Read `port = N` from a postgresql.conf (last active assignment wins).
pub fn parse_port(content: &str) -> Option<u16> {
    let mut found = None;
    for line in content.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("port") {
                if let Ok(port) = value.trim().trim_matches('\'').parse::<u16>() {
                    if port != 0 {
                        found = Some(port);
                    }
                }
            }
        }
    }
    found
}

pub const CONFIG_VERSION: u32 = 1;

/// Managed `postgresql.conf`. Loopback only; the socket lives in the app's tmp dir.
pub fn render_config(socket_dir: &str, log_file: &str) -> String {
    format!(
        "# configVersion: {CONFIG_VERSION}\n\
# Managed by LinuxDevStackBox. Edits are preserved across upgrades unless the\n\
# configVersion is bumped, which triggers a migration.\n\
listen_addresses = '127.0.0.1'\n\
port = {DEFAULT_PORT}\n\
max_connections = 100\n\
unix_socket_directories = '{socket_dir}'\n\
shared_buffers = 128MB\n\
dynamic_shared_memory_type = posix\n\
log_destination = 'stderr'\n\
logging_collector = off\n\
log_line_prefix = '%m [%p] %q%u@%d '\n\
log_timezone = 'UTC'\n\
timezone = 'UTC'\n\
datestyle = 'iso, mdy'\n\
lc_messages = 'C'\n\
default_text_search_config = 'pg_catalog.english'\n\
# Log file is written by pg_ctl: {log_file}\n"
    )
}

/// Managed `pg_hba.conf`: loopback and the local socket only, `trust`
/// authentication (the same model as the default MySQL root account).
pub fn render_hba() -> &'static str {
    "# Managed by LinuxDevStackBox. Local development only: loopback connections are trusted.\n\
# TYPE  DATABASE  USER  ADDRESS        METHOD\n\
local   all       all                  trust\n\
host    all       all   127.0.0.1/32   trust\n\
host    all       all   ::1/128        trust\n"
}

/// Pull the first `ERROR:`/`FATAL:` line out of psql/pg_ctl stderr without the
/// statement text (which can contain a password literal).
pub fn first_error(stderr: &str) -> String {
    stderr
        .lines()
        .map(str::trim)
        .find(|l| {
            let l = l.trim_start_matches("psql:").trim_start_matches(|c: char| c.is_ascii_digit() || c == ':' || c == '-');
            let l = l.trim_start();
            l.starts_with("ERROR:") || l.starts_with("FATAL:") || l.contains("ERROR:") || l.contains("FATAL:")
        })
        .map(|l| {
            l.find("ERROR:")
                .or_else(|| l.find("FATAL:"))
                .map(|i| l[i..].to_string())
                .unwrap_or_else(|| l.to_string())
        })
        .unwrap_or_else(|| stderr.lines().next().unwrap_or("unknown error").trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_and_literals_are_escaped() {
        assert_eq!(quote_ident("a\"b"), "\"a\"\"b\"");
        assert_eq!(quote_literal("it's \\ ok"), "'it''s \\ ok'");
    }

    #[test]
    fn names_are_validated() {
        assert!(validate_database_name("my-db_1").is_ok());
        for bad in ["", " ", "-x", "a b", "a;drop", "a\"b", &"x".repeat(64)] {
            assert!(validate_database_name(bad).is_err(), "{bad}");
            assert!(validate_role_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn system_objects_are_protected() {
        for n in ["postgres", "POSTGRES", " template0 ", "template1"] {
            assert!(ensure_user_database(n).is_err());
        }
        assert!(ensure_user_database("shop").is_ok());
        for n in ["postgres", "pg_monitor", "PG_READ_ALL_DATA"] {
            assert!(ensure_deletable_role(n).is_err());
        }
        assert!(ensure_deletable_role("app").is_ok());
    }

    #[test]
    fn version_is_parsed() {
        assert_eq!(parse_version("postgres (PostgreSQL) 16.4 (Debian 16.4-1.pgdg120+1)\n").as_deref(), Some("16.4"));
        assert_eq!(parse_version("postgres (PostgreSQL) 17beta1\n").as_deref(), Some("17beta1"));
        assert_eq!(parse_version("garbage"), None);
    }

    #[test]
    fn port_is_parsed() {
        assert_eq!(parse_port("#port = 1\nport = 5433 # x\n"), Some(5433));
        assert_eq!(parse_port("port = '5434'"), Some(5434));
        assert_eq!(parse_port("# nothing"), None);
        assert_eq!(parse_port(&render_config("/tmp/x", "/tmp/y.log")), Some(5432));
    }

    #[test]
    fn errors_hide_statement_text() {
        let stderr = "psql:<stdin>:3: ERROR:  role \"x\" already exists\nLINE 1: CREATE ROLE \"x\" PASSWORD 'secret'\n";
        let e = first_error(stderr);
        assert!(e.starts_with("ERROR:"), "{e}");
        assert!(!e.contains("secret"));
        assert!(first_error("psql: error: connection to server failed\n").contains("connection"));
    }

    #[test]
    fn secret_validation() {
        assert!(validate_secret("pw").is_ok());
        assert!(validate_secret("a\0b").is_err());
    }
}
