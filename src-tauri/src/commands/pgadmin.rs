// pgAdmin 4 (web UI for PostgreSQL), installed on demand into a private Python
// virtual environment under the user data directory and run in desktop mode
// (no login) on 127.0.0.1:5050. Nothing is installed system-wide.

use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;
use tokio::time::sleep;

use crate::utils::database_lock::DatabaseLock;
use crate::utils::paths::{find_in_path, get_user_data_root, user_logs_dir};
use crate::utils::process::{create_hidden_command, kill_pid};

pub const PGADMIN_PORT: u16 = 5050;
static INSTALL_LOCK: DatabaseLock = DatabaseLock::new();

fn root() -> PathBuf {
    let p = get_user_data_root().join("pgadmin");
    let _ = std::fs::create_dir_all(&p);
    p
}
fn venv() -> PathBuf {
    root().join("venv")
}
fn data() -> PathBuf {
    root().join("data")
}
fn pid_file() -> PathBuf {
    root().join("pgadmin.pid")
}
fn exe() -> PathBuf {
    venv().join("bin").join("pgadmin4")
}

#[derive(Serialize)]
pub struct PgAdminStatus {
    pub installed: bool,
    pub running: bool,
    pub installing: bool,
    pub port: u16,
    pub url: String,
}

fn running_pid() -> Option<u32> {
    let pid: u32 = std::fs::read_to_string(pid_file()).ok()?.trim().parse().ok()?;
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    // Only a process started from our virtual environment counts.
    String::from_utf8_lossy(&cmdline).contains(venv().to_string_lossy().as_ref()).then_some(pid)
}

fn port_open() -> bool {
    use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
    TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, PGADMIN_PORT).into(),
        Duration::from_millis(300),
    )
    .is_ok()
}

pub fn is_running() -> bool {
    running_pid().is_some()
}

#[tauri::command]
pub async fn get_pgadmin_status() -> Result<PgAdminStatus, String> {
    Ok(PgAdminStatus {
        installed: exe().is_file(),
        running: is_running() && port_open(),
        installing: INSTALL_LOCK.is_busy(),
        port: PGADMIN_PORT,
        url: format!("http://127.0.0.1:{PGADMIN_PORT}/browser/"),
    })
}

/// `site-packages/pgadmin4` of the virtual environment.
fn package_dir() -> Option<PathBuf> {
    let lib = venv().join("lib");
    std::fs::read_dir(lib).ok()?.flatten().find_map(|e| {
        let candidate = e.path().join("site-packages").join("pgadmin4");
        candidate.is_dir().then_some(candidate)
    })
}

/// Desktop-mode settings: single user, no login, no update pings, private data dir.
fn write_local_config() -> Result<(), String> {
    let package = package_dir().ok_or("pgAdmin package directory was not found")?;
    let data = data();
    std::fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    let q = |p: PathBuf| p.to_string_lossy().replace('\\', "\\\\").replace('\'', "\\'");
    let content = format!(
        "# Managed by LinuxDevStackBox\n\
import os\n\
DATA_DIR = '{data}'\n\
LOG_FILE = '{log}'\n\
SQLITE_PATH = os.path.join(DATA_DIR, 'pgadmin4.db')\n\
SESSION_DB_PATH = os.path.join(DATA_DIR, 'sessions')\n\
STORAGE_DIR = os.path.join(DATA_DIR, 'storage')\n\
SERVER_MODE = False\n\
MASTER_PASSWORD_REQUIRED = False\n\
UPGRADE_CHECK_ENABLED = False\n\
DEFAULT_SERVER = '127.0.0.1'\n\
DEFAULT_SERVER_PORT = {PGADMIN_PORT}\n",
        data = q(data),
        log = q(user_logs_dir().join("pgadmin4.log")),
    );
    std::fs::write(package.join("config_local.py"), content)
        .map_err(|e| format!("Could not write the pgAdmin configuration: {e}"))
}

#[tauri::command]
pub async fn install_pgadmin() -> Result<String, String> {
    let _lock = INSTALL_LOCK.try_lock().map_err(|_| "pgAdmin is already being installed.")?;
    tauri::async_runtime::spawn_blocking(|| {
        if exe().is_file() {
            write_local_config()?;
            return Ok("pgAdmin 4 is already installed".to_string());
        }
        let python = find_in_path("python3")
            .ok_or("Python 3 was not found. Install python3 (and python3-venv on Debian/Ubuntu) to use pgAdmin 4.")?;
        let log = user_logs_dir().join("pgadmin-install.log");
        let log_file = |append: bool| -> Result<std::fs::File, String> {
            std::fs::OpenOptions::new()
                .create(true)
                .write(true)
                .append(append)
                .truncate(!append)
                .open(&log)
                .map_err(|e| e.to_string())
        };

        let venv_dir = venv();
        let _ = std::fs::remove_dir_all(&venv_dir);
        let out = log_file(false)?;
        let status = create_hidden_command(&python.to_string_lossy())
            .args(["-m", "venv"])
            .arg(&venv_dir)
            .stdout(out.try_clone().map_err(|e| e.to_string())?)
            .stderr(out)
            .status()
            .map_err(|e| format!("Could not run python3: {e}"))?;
        if !status.success() {
            let _ = std::fs::remove_dir_all(&venv_dir);
            return Err("Could not create a Python virtual environment. On Debian/Ubuntu install the python3-venv package.".into());
        }

        let out = log_file(true)?;
        let status = create_hidden_command(&venv_dir.join("bin").join("pip").to_string_lossy())
            .args(["install", "--disable-pip-version-check", "--no-input", "pgadmin4"])
            .stdout(out.try_clone().map_err(|e| e.to_string())?)
            .stderr(out)
            .status()
            .map_err(|e| format!("Could not run pip: {e}"))?;
        if !status.success() || !exe().is_file() {
            let _ = std::fs::remove_dir_all(&venv_dir);
            return Err(format!(
                "pgAdmin 4 could not be installed (internet access to PyPI is required). Details: {}",
                log.display()
            ));
        }
        write_local_config()?;
        Ok("pgAdmin 4 installed".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn start_pgadmin() -> Result<bool, String> {
    if !exe().is_file() {
        return Err("pgAdmin 4 is not installed yet.".into());
    }
    if is_running() && port_open() {
        return Ok(true);
    }
    if port_open() {
        return Err(format!("Port {PGADMIN_PORT} is already used by another program."));
    }
    write_local_config()?;

    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(user_logs_dir().join("pgadmin.log"))
        .map_err(|e| e.to_string())?;
    let child = create_hidden_command(&exe().to_string_lossy())
        .env("PGADMIN_SERVER_MODE", "OFF")
        .stdin(std::process::Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log)
        .spawn()
        .map_err(|e| format!("Failed to start pgAdmin 4: {e}"))?;
    std::fs::write(pid_file(), child.id().to_string()).map_err(|e| e.to_string())?;
    // The child is reaped by the OS when the app exits; `stop_pgadmin` ends it earlier.
    drop(child);

    // First start creates the configuration database and can take a while.
    for _ in 0..120 {
        if port_open() {
            return Ok(true);
        }
        if running_pid().is_none() {
            return Err("pgAdmin 4 exited during start-up. See logs/pgadmin.log.".into());
        }
        sleep(Duration::from_millis(500)).await;
    }
    Err("pgAdmin 4 did not become ready in time. See logs/pgadmin.log.".into())
}

#[tauri::command]
pub async fn stop_pgadmin() -> Result<bool, String> {
    if let Some(pid) = running_pid() {
        kill_pid(pid)?;
    }
    let _ = std::fs::remove_file(pid_file());
    Ok(true)
}
