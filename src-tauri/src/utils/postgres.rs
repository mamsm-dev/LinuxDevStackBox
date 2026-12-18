//! PostgreSQL runtime helpers: binary discovery, user data paths, pinned client
//! commands and a small query runner. Pure string logic lives in
//! `postgres_sql`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::utils::paths::{
    find_in_path, get_installation_path, get_user_data_root, user_config_dir, user_logs_dir,
    user_tmp_dir,
};
use crate::utils::postgres_sql::{self as sql, SUPERUSER};
use crate::utils::process::create_hidden_command;

pub fn data_dir() -> PathBuf {
    let p = get_user_data_root().join("postgres-data");
    let _ = std::fs::create_dir_all(get_user_data_root());
    p
}

pub fn config_path() -> PathBuf {
    user_config_dir().join("postgresql.conf")
}

pub fn hba_path() -> PathBuf {
    user_config_dir().join("pg_hba.conf")
}

pub fn log_path() -> PathBuf {
    user_logs_dir().join("postgres.log")
}

/// Unix sockets have a ~100 byte path limit, so the socket directory is the
/// short tmp dir rather than the data dir.
pub fn socket_dir() -> PathBuf {
    user_tmp_dir()
}

pub fn backups_dir() -> PathBuf {
    let p = crate::utils::paths::user_backups_dir().join("postgres");
    let _ = std::fs::create_dir_all(&p);
    p
}

pub fn postgres_port() -> u16 {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|c| sql::parse_port(&c))
        .unwrap_or(sql::DEFAULT_PORT)
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p)
        .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

/// Version directories of distro layouts, newest first:
/// Debian/Ubuntu `/usr/lib/postgresql/<n>/bin`, PGDG RPM `/usr/pgsql-<n>/bin`,
/// Fedora/Arch put the server in `/usr/bin` (found through PATH).
fn versioned_bin_dirs() -> Vec<PathBuf> {
    let mut found: Vec<(u32, PathBuf)> = Vec::new();
    let mut scan = |root: &str, prefix: &str| {
        if let Ok(entries) = std::fs::read_dir(root) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                let digits = name.strip_prefix(prefix).unwrap_or(&name);
                if let Ok(major) = digits.parse::<u32>() {
                    found.push((major, e.path().join("bin")));
                }
            }
        }
    };
    scan("/usr/lib/postgresql", "");
    scan("/usr/lib64/postgresql", "");
    scan("/usr", "pgsql-");
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, p)| p).collect()
}

/// Bundled `postgres/bin`, then PATH, then the versioned distro directories.
pub fn find_bin(name: &str) -> Option<PathBuf> {
    let base = get_installation_path();
    let bundled = base.join("postgres").join("bin").join(name);
    if is_executable(&bundled) {
        return Some(bundled);
    }
    if let Some(p) = find_in_path(name) {
        return Some(p);
    }
    versioned_bin_dirs()
        .into_iter()
        .map(|d| d.join(name))
        .find(|p| is_executable(p))
}

/// Path used in "not found" messages.
pub fn expect_bin(name: &str) -> Result<PathBuf, String> {
    find_bin(name).ok_or_else(|| {
        format!(
            "PostgreSQL ('{name}') was not found. Install the PostgreSQL server package, \
             e.g. `sudo apt install postgresql`, `sudo dnf install postgresql-server` or \
             `sudo pacman -S postgresql`. LinuxDevStackBox runs its own instance; you do not need to enable the system service."
        )
    })
}

pub fn server_version() -> Option<String> {
    let exe = find_bin("postgres")?;
    let out = create_hidden_command(&exe.to_string_lossy()).arg("--version").output().ok()?;
    sql::parse_version(&String::from_utf8_lossy(&out.stdout))
}

/// Major version number from `16.4` / `17beta1`.
pub fn major_of(version: &str) -> Option<u32> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .and_then(|s| s.parse().ok())
}

/// Major version recorded in an initialised cluster.
pub fn cluster_major() -> Option<u32> {
    std::fs::read_to_string(data_dir().join("PG_VERSION"))
        .ok()
        .and_then(|s| major_of(s.trim()))
}

pub fn is_initialized() -> bool {
    data_dir().join("PG_VERSION").is_file()
}

/// PID of the postmaster that owns OUR data directory, if it is alive.
/// This cannot be confused with a system-wide PostgreSQL that runs the same
/// binary but another data directory.
pub fn our_postmaster_pid() -> Option<u32> {
    let raw = std::fs::read_to_string(data_dir().join("postmaster.pid")).ok()?;
    let pid: u32 = raw.lines().next()?.trim().parse().ok()?;
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let state_ok = stat
        .rsplit(')')
        .next()
        .map(|rest| !rest.trim_start().starts_with('Z'))
        .unwrap_or(false);
    if !state_ok {
        return None;
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).ok()?;
    let name = exe.file_name()?.to_string_lossy().into_owned();
    // The binary is called `postgres` (older packages: `postmaster`).
    (name == "postgres" || name == "postmaster").then_some(pid)
}

pub fn is_running() -> bool {
    our_postmaster_pid().is_some()
}

pub fn running_as_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("Uid:"))
                .and_then(|l| l.split_whitespace().nth(1).map(|v| v == "0"))
        })
        .unwrap_or(false)
}

fn base_client(program: &str) -> Result<Command, String> {
    let exe = expect_bin(program)?;
    let mut cmd = create_hidden_command(&exe.to_string_lossy());
    // Never let ambient PG* variables redirect us to another server.
    for var in ["PGSERVICE", "PGSERVICEFILE", "PGDATABASE", "PGOPTIONS", "PGPASSFILE", "PGSSLMODE"] {
        cmd.env_remove(var);
    }
    cmd.env("PGCONNECT_TIMEOUT", "5");
    cmd.env("PGHOST", "127.0.0.1");
    cmd.env("PGPORT", postgres_port().to_string());
    cmd.env("PGUSER", SUPERUSER);
    Ok(cmd)
}

fn connection_args(cmd: &mut Command) {
    cmd.args(["-h", "127.0.0.1", "-p"]).arg(postgres_port().to_string()).args(["-U", SUPERUSER]);
}

/// `psql` pinned to LinuxDevStackBox's server. Scripts come on stdin.
pub fn psql_command(database: &str) -> Result<Command, String> {
    let mut cmd = base_client("psql")?;
    connection_args(&mut cmd);
    cmd.args(["-X", "-q", "-v", "ON_ERROR_STOP=1", "-A", "-t", "-F", "\t", "-d", database]);
    Ok(cmd)
}

pub fn pg_dump_command() -> Result<Command, String> {
    let mut cmd = base_client("pg_dump")?;
    connection_args(&mut cmd);
    Ok(cmd)
}

pub fn pg_dumpall_command() -> Result<Command, String> {
    let mut cmd = base_client("pg_dumpall")?;
    connection_args(&mut cmd);
    Ok(cmd)
}

/// Run SQL through psql stdin (statements and secrets never appear in argv).
pub fn query(database: &str, statements: &str) -> Result<String, String> {
    let mut child = psql_command(database)?
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start psql: {e}"))?;
    let mut input = child.stdin.take().ok_or("psql input unavailable")?;
    let script = format!("{}{}\n", sql::psql_prelude(), statements);
    let writer = std::thread::spawn(move || input.write_all(script.as_bytes()));
    let output = child.wait_with_output().map_err(|e| format!("Could not wait for psql: {e}"))?;
    let _ = writer.join();
    if !output.status.success() {
        return Err(format!("PostgreSQL: {}", sql::first_error(&String::from_utf8_lossy(&output.stderr))));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn ensure_running() -> Result<(), String> {
    if !is_running() {
        return Err("LinuxDevStackBox PostgreSQL is not running. Start PostgreSQL from the Services page.".into());
    }
    Ok(())
}

fn normalize(p: &str) -> String {
    let mut s = p.trim().trim_matches('"').to_string();
    while s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// The pinned client must have reached our own data directory.
pub fn verify_data_dir() -> Result<(), String> {
    let actual = query("postgres", "SHOW data_directory;")?;
    let actual = normalize(&actual);
    let expected = normalize(&data_dir().to_string_lossy());
    let same = actual == expected
        || std::fs::canonicalize(&actual)
            .ok()
            .zip(std::fs::canonicalize(&expected).ok())
            .is_some_and(|(a, b)| a == b);
    if !same {
        return Err(format!(
            "Connected to the wrong PostgreSQL instance (data directory: {actual}). Expected {expected}. \
             Stop other PostgreSQL servers on this port (system service, Docker) or change the port in the PostgreSQL config."
        ));
    }
    Ok(())
}

/// Guard + instance verification before data-bearing queries.
pub fn prepare_client() -> Result<(), String> {
    ensure_running()?;
    verify_data_dir()
}

/// Quote a value for pg_ctl's `-o` option string (it is handed to a shell).
pub fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_quoting_survives_spaces_and_quotes() {
        assert_eq!(shell_quote("/home/a b/x"), "'/home/a b/x'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn major_versions() {
        assert_eq!(major_of("16.4"), Some(16));
        assert_eq!(major_of("17beta1"), Some(17));
        assert_eq!(major_of("x"), None);
    }

    #[test]
    fn data_directory_comparison_ignores_trailing_slash() {
        assert_eq!(normalize("/a/b/\n"), normalize("/a/b"));
    }
}
