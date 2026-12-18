//! Generic helper for long-running developer processes (Redis, MongoDB,
//! Mailpit, Node.js apps). A process is identified by a *key*; its pid and
//! start time are recorded under `<data>/run/<key>.pid` so a later session can
//! tell a live process of ours from a recycled pid.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::utils::paths::{get_user_data_root, user_logs_dir};

/// Keys become file names, so they are restricted to `[a-z0-9-]{1,64}`.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= 64
        && key.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

fn run_dir() -> PathBuf {
    let p = get_user_data_root().join("run");
    let _ = std::fs::create_dir_all(&p);
    p
}

fn pid_file(key: &str) -> PathBuf {
    run_dir().join(format!("{key}.pid"))
}

pub fn log_file(key: &str) -> PathBuf {
    user_logs_dir().join(format!("{key}.log"))
}

/// Field 22 (`starttime`) of /proc/<pid>/stat, plus whether the process is a zombie.
pub fn proc_start_time(stat: &str) -> Option<(u64, bool)> {
    // The command name is in parentheses and may contain spaces.
    let rest = stat.rsplit_once(')')?.1.trim_start();
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // `rest` starts at field 3 (state); starttime is field 22 => index 19.
    let zombie = fields.first().is_some_and(|s| *s == "Z" || *s == "X");
    let start = fields.get(19)?.parse().ok()?;
    Some((start, zombie))
}

fn read_start(pid: u32) -> Option<(u64, bool)> {
    proc_start_time(&std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?)
}

/// Live pid recorded for `key`, or `None` (and a stale file is removed).
pub fn running_pid(key: &str) -> Option<u32> {
    let raw = std::fs::read_to_string(pid_file(key)).ok()?;
    let mut parts = raw.split_whitespace();
    let pid: u32 = parts.next()?.parse().ok()?;
    let recorded: u64 = parts.next()?.parse().ok()?;
    match read_start(pid) {
        Some((start, false)) if start == recorded => Some(pid),
        _ => {
            let _ = std::fs::remove_file(pid_file(key));
            None
        }
    }
}

pub struct SpawnOptions<'a> {
    pub key: &'a str,
    pub cwd: Option<&'a std::path::Path>,
    pub envs: Vec<(String, String)>,
}

/// Start `command` detached from the app's terminal in its own process group,
/// output appended to the key's log file. Returns the pid.
pub fn spawn(mut command: Command, options: SpawnOptions<'_>) -> Result<u32, String> {
    if !valid_key(options.key) {
        return Err("Invalid process key".into());
    }
    if running_pid(options.key).is_some() {
        return Err("Already running".into());
    }
    let log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_file(options.key))
        .map_err(|e| format!("Cannot open the log file: {e}"))?;
    let log_err = log.try_clone().map_err(|e| e.to_string())?;
    if let Some(cwd) = options.cwd {
        command.current_dir(cwd);
    }
    for (k, v) in options.envs {
        command.env(k, v);
    }
    command
        .stdin(Stdio::null())
        .stdout(Stdio::from(log))
        .stderr(Stdio::from(log_err))
        // Own process group: the whole tree can be signalled and Ctrl+C in a
        // launching terminal does not reach it.
        .process_group(0);
    let mut child = command.spawn().map_err(|e| format!("Failed to start: {e}"))?;
    let pid = child.id();
    // Reap the child when it exits so it never lingers as a zombie.
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    // The process may already be gone (bad arguments); record only a live one.
    std::thread::sleep(Duration::from_millis(150));
    let Some((start, false)) = read_start(pid) else {
        return Err(format!("The process exited immediately. See {}", log_file(options.key).display()));
    };
    let mut file = File::create(pid_file(options.key)).map_err(|e| e.to_string())?;
    write!(file, "{pid} {start}").map_err(|e| e.to_string())?;
    Ok(pid)
}

fn signal_group(pid: u32, signal: &str) {
    // Negative pid = the whole process group created by `spawn`.
    let _ = Command::new("kill").args([signal, "--", &format!("-{pid}")]).status();
}

/// Stop the process group: SIGTERM, then SIGKILL after `grace`.
pub fn stop(key: &str, grace: Duration) -> Result<(), String> {
    let Some(pid) = running_pid(key) else { return Ok(()) };
    signal_group(pid, "-TERM");
    let deadline = Instant::now() + grace;
    while Instant::now() < deadline {
        if running_pid(key).is_none() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    signal_group(pid, "-KILL");
    std::thread::sleep(Duration::from_millis(200));
    if running_pid(key).is_some() {
        return Err("The process did not exit after SIGKILL".into());
    }
    let _ = std::fs::remove_file(pid_file(key));
    Ok(())
}

/// Last `lines` lines of the key's log (empty when it does not exist).
pub fn tail_log(key: &str, lines: usize) -> Result<String, String> {
    if !valid_key(key) {
        return Err("Invalid log name".into());
    }
    let content = match std::fs::read(log_file(key)) {
        Ok(bytes) => bytes,
        Err(_) => return Ok(String::new()),
    };
    // Only the tail matters; avoid decoding multi-megabyte logs.
    let tail = if content.len() > 512 * 1024 { &content[content.len() - 512 * 1024..] } else { &content[..] };
    let text = String::from_utf8_lossy(tail);
    let all: Vec<&str> = text.lines().collect();
    Ok(all[all.len().saturating_sub(lines)..].join("\n"))
}

pub fn clear_log(key: &str) {
    if valid_key(key) {
        let _ = std::fs::write(log_file(key), b"");
    }
}

pub fn port_in_use(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(250),
    )
    .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_restricted() {
        assert!(valid_key("node-my-app-1a2b"));
        for bad in ["", "../x", "A", "a b", "a/b", &"x".repeat(65)] {
            assert!(!valid_key(bad), "{bad}");
        }
    }

    #[test]
    fn stat_parsing_handles_odd_command_names() {
        let stat = "1234 (my (weird) app) S 1 1234 1234 0 -1 4194560 100 0 0 0 1 2 0 0 20 0 1 0 987654 1000 100 18446744073709551615";
        assert_eq!(proc_start_time(stat), Some((987654, false)));
        let zombie = stat.replace(") S ", ") Z ");
        assert_eq!(proc_start_time(&zombie), Some((987654, true)));
        assert_eq!(proc_start_time("garbage"), None);
    }
}
