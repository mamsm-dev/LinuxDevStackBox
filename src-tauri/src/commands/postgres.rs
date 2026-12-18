// PostgreSQL service and database management commands.
//
// LinuxDevStackBox runs its own PostgreSQL instance (separate data directory,
// loopback only, port 5432 by default) next to MariaDB/MySQL. The server and
// client tools come from the system packages (or a bundled `postgres/` dir).

use std::time::Duration;

use serde::Serialize;
use tokio::time::sleep;

use crate::types::ServiceInfo;
use crate::utils::config_version::needs_config_migration;
use crate::utils::database_lock::DatabaseLock;
use crate::utils::paths::{user_config_dir, user_logs_dir};
use crate::utils::postgres as pg;
use crate::utils::postgres_sql::{self as sql, quote_ident, quote_literal};
use crate::utils::process::{create_hidden_command, ensure_port_available, kill_pid};

/// One database operation at a time (backup, restore, DDL).
pub static POSTGRES_DATA_LOCK: DatabaseLock = DatabaseLock::new();

const LOG_ROTATE_BYTES: u64 = 10 * 1024 * 1024;

fn is_port_listening(port: u16) -> bool {
    use std::net::{Ipv4Addr, SocketAddrV4, TcpStream};
    TcpStream::connect_timeout(
        &SocketAddrV4::new(Ipv4Addr::LOCALHOST, port).into(),
        Duration::from_millis(300),
    )
    .is_ok()
}

// ---------------------------------------------------------------------------
// Configuration
// ---------------------------------------------------------------------------

pub async fn ensure_postgres_config() -> Result<(), String> {
    let config = pg::config_path();
    let needs_write = match std::fs::read_to_string(&config) {
        Ok(content) => needs_config_migration(&content, sql::CONFIG_VERSION),
        Err(_) => true,
    };
    if needs_write {
        let content = sql::render_config(
            &pg::socket_dir().to_string_lossy(),
            &pg::log_path().to_string_lossy(),
        );
        // Keep the user's chosen port across a migration.
        let content = match std::fs::read_to_string(&config).ok().and_then(|c| sql::parse_port(&c)) {
            Some(port) if port != sql::DEFAULT_PORT => {
                content.replace(&format!("port = {}", sql::DEFAULT_PORT), &format!("port = {port}"))
            }
            _ => content,
        };
        std::fs::create_dir_all(user_config_dir()).map_err(|e| e.to_string())?;
        std::fs::write(&config, content).map_err(|e| format!("Failed to write PostgreSQL config: {e}"))?;
    }
    // The access rules are always ours; they are what keeps the server on loopback.
    let hba = pg::hba_path();
    if !hba.exists() {
        std::fs::write(&hba, sql::render_hba()).map_err(|e| format!("Failed to write pg_hba.conf: {e}"))?;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Service lifecycle
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_postgres_status() -> Result<ServiceInfo, String> {
    let pid = pg::our_postmaster_pid();
    Ok(ServiceInfo {
        running: pid.is_some(),
        pid,
        port: Some(pg::postgres_port()),
        version: pg::server_version(),
    })
}

fn initialize_cluster() -> Result<(), String> {
    if pg::is_initialized() {
        return Ok(());
    }
    let initdb = pg::expect_bin("initdb")?;
    let data = pg::data_dir();

    let run = |locale: Option<&str>| -> Result<std::process::Output, String> {
        let mut cmd = create_hidden_command(&initdb.to_string_lossy());
        cmd.arg("-D").arg(&data)
            .args(["-U", sql::SUPERUSER, "-E", "UTF8", "--auth-local=trust", "--auth-host=trust"]);
        if let Some(locale) = locale {
            cmd.arg(format!("--locale={locale}"));
        }
        cmd.stdin(std::process::Stdio::null())
            .output()
            .map_err(|e| format!("Failed to run initdb: {e}"))
    };

    // C.UTF-8 exists on practically every modern distro; fall back to the
    // environment's locale when it does not.
    let mut output = run(Some("C.UTF-8"))?;
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&data);
        output = run(None)?;
    }
    if !output.status.success() {
        let _ = std::fs::remove_dir_all(&data);
        return Err(format!(
            "PostgreSQL initialization failed: {}{}",
            String::from_utf8_lossy(&output.stderr).trim(),
            String::from_utf8_lossy(&output.stdout).trim()
        ));
    }
    Ok(())
}

fn rotate_log_if_large() {
    let log = pg::log_path();
    if std::fs::metadata(&log).map(|m| m.len() > LOG_ROTATE_BYTES).unwrap_or(false) {
        let _ = std::fs::rename(&log, user_logs_dir().join("postgres.log.1"));
    }
}

fn log_tail(lines: usize) -> String {
    let content = std::fs::read_to_string(pg::log_path()).unwrap_or_default();
    let all: Vec<&str> = content.lines().collect();
    all[all.len().saturating_sub(lines)..].join("\n")
}

#[tauri::command]
pub async fn start_postgres() -> Result<bool, String> {
    pg::expect_bin("postgres")?;
    let pg_ctl = pg::expect_bin("pg_ctl")?;

    if pg::is_running() {
        return Ok(true);
    }
    if pg::running_as_root() {
        return Err("PostgreSQL refuses to run as root. Start LinuxDevStackBox as a normal user.".into());
    }

    ensure_postgres_config().await?;

    // A cluster written by another major version cannot be started by this server.
    if let (Some(cluster), Some(server)) = (pg::cluster_major(), pg::server_version().as_deref().and_then(pg::major_of)) {
        if cluster != server {
            return Err(format!(
                "The PostgreSQL data was created by version {cluster}, but the installed server is version {server}. \
                 Install PostgreSQL {cluster}, or back up with it and move the data to a fresh {} directory.",
                pg::data_dir().display()
            ));
        }
    }

    initialize_cluster()?;

    let port = pg::postgres_port();
    ensure_port_available(port, "PostgreSQL")?;

    rotate_log_if_large();
    let options = format!(
        "-c config_file={} -c hba_file={}",
        pg::shell_quote(&pg::config_path().to_string_lossy()),
        pg::shell_quote(&pg::hba_path().to_string_lossy())
    );
    let output = create_hidden_command(&pg_ctl.to_string_lossy())
        .arg("-D").arg(pg::data_dir())
        .arg("-l").arg(pg::log_path())
        .args(["-w", "-t", "30", "-o", &options, "start"])
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("Failed to start PostgreSQL: {e}"))?;

    if !output.status.success() {
        return Err(format!(
            "PostgreSQL failed to start. {}\n{}",
            String::from_utf8_lossy(&output.stderr).trim(),
            log_tail(8)
        ));
    }

    // pg_ctl -w already waits for readiness; confirm the port for safety.
    for _ in 0..10 {
        if is_port_listening(port) {
            return Ok(true);
        }
        sleep(Duration::from_millis(300)).await;
    }
    Err(format!("PostgreSQL started but port {port} is not listening. Check the PostgreSQL log."))
}

#[tauri::command]
pub async fn stop_postgres() -> Result<bool, String> {
    let _lock = POSTGRES_DATA_LOCK
        .try_lock()
        .map_err(|_| "A database operation is running. Cancel it or wait before stopping PostgreSQL.")?;
    if !pg::is_running() {
        return Ok(true);
    }

    if let Some(pg_ctl) = pg::find_bin("pg_ctl") {
        let _ = create_hidden_command(&pg_ctl.to_string_lossy())
            .arg("-D").arg(pg::data_dir())
            .args(["stop", "-m", "fast", "-w", "-t", "30"])
            .stdin(std::process::Stdio::null())
            .output();
    }
    for _ in 0..20 {
        if !pg::is_running() {
            return Ok(true);
        }
        sleep(Duration::from_millis(250)).await;
    }

    if let Some(pid) = pg::our_postmaster_pid() {
        kill_pid(pid)?;
    }
    sleep(Duration::from_millis(300)).await;
    if pg::is_running() {
        Err("LinuxDevStackBox PostgreSQL is still running after the shutdown attempts.".into())
    } else {
        Ok(true)
    }
}

#[tauri::command]
pub async fn toggle_postgres() -> Result<bool, String> {
    if pg::is_running() {
        stop_postgres().await?;
        Ok(false)
    } else {
        start_postgres().await?;
        Ok(true)
    }
}

#[tauri::command]
pub async fn test_postgres_config() -> Result<String, String> {
    let postgres = pg::expect_bin("postgres")?;
    ensure_postgres_config().await?;
    if !pg::is_initialized() {
        return Ok("PostgreSQL config written. It is validated once the server has been started for the first time.".into());
    }
    let output = create_hidden_command(&postgres.to_string_lossy())
        .arg("-C").arg("port")
        .arg("-D").arg(pg::data_dir())
        .arg("-c").arg(format!("config_file={}", pg::config_path().display()))
        .arg("-c").arg(format!("hba_file={}", pg::hba_path().display()))
        .output()
        .map_err(|e| format!("Failed to run postgres: {e}"))?;
    if output.status.success() {
        Ok("PostgreSQL config validation PASSED".into())
    } else {
        Err(format!("PostgreSQL config validation FAILED\n{}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

/// Used by `config::validate_file`: parse a candidate postgresql.conf.
pub fn validate_config_file(path: &std::path::Path) -> Result<(), String> {
    let postgres = pg::expect_bin("postgres")?;
    // `postgres -C` needs an initialised data directory; before the first start
    // there is nothing to validate against.
    if !pg::is_initialized() {
        return Ok(());
    }
    let output = create_hidden_command(&postgres.to_string_lossy())
        .arg("-C").arg("port")
        .arg("-D").arg(pg::data_dir())
        .arg("-c").arg(format!("config_file={}", path.display()))
        .arg("-c").arg(format!("hba_file={}", pg::hba_path().display()))
        .output()
        .map_err(|e| format!("Cannot validate configuration: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!("Configuration was not saved. {}", String::from_utf8_lossy(&output.stderr).trim()))
    }
}

// ---------------------------------------------------------------------------
// Databases
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PostgresDatabase {
    pub name: String,
    pub owner: String,
    pub table_count: u64,
    pub view_count: u64,
    pub size_bytes: u64,
}

fn parse_u64(value: &str) -> u64 {
    value.trim().parse().unwrap_or(0)
}

#[tauri::command]
pub async fn list_postgres_databases() -> Result<Vec<PostgresDatabase>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        pg::prepare_client()?;
        let raw = pg::query(
            "postgres",
            "SELECT d.datname, pg_get_userbyid(d.datdba), pg_database_size(d.datname) \
             FROM pg_database d WHERE NOT d.datistemplate AND d.datname <> 'postgres' ORDER BY d.datname;",
        )?;
        let mut databases = Vec::new();
        for line in raw.lines().filter(|l| !l.trim().is_empty()) {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() != 3 {
                return Err("Invalid database metadata response".to_string());
            }
            // Table/view counts need a connection to each database; a database
            // that refuses connections still gets listed.
            let counts = pg::query(
                cols[0],
                "SELECT count(*) FILTER (WHERE c.relkind IN ('r','p')), \
                        count(*) FILTER (WHERE c.relkind IN ('v','m')) \
                 FROM pg_class c JOIN pg_namespace n ON n.oid = c.relnamespace \
                 WHERE n.nspname NOT IN ('pg_catalog','information_schema') AND n.nspname NOT LIKE 'pg\\_toast%';",
            )
            .unwrap_or_default();
            let mut parts = counts.trim().split('\t');
            databases.push(PostgresDatabase {
                name: cols[0].to_string(),
                owner: cols[1].to_string(),
                size_bytes: parse_u64(cols[2]),
                table_count: parse_u64(parts.next().unwrap_or("0")),
                view_count: parse_u64(parts.next().unwrap_or("0")),
            });
        }
        Ok(databases)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// `CREATE DATABASE` for a UTF-8 database cloned from template0 with the
/// cluster's own collation (template0 needs it spelled out).
fn create_database_statement(name: &str, owner: Option<&str>) -> Result<String, String> {
    let mut statement = format!("CREATE DATABASE {} ENCODING 'UTF8' TEMPLATE template0", quote_ident(name));
    let collation = pg::query("postgres", "SELECT coalesce(datcollate, '') FROM pg_database WHERE datname = 'template1';")?;
    let collation = collation.trim();
    if !collation.is_empty() {
        statement.push_str(&format!(" LC_COLLATE {c} LC_CTYPE {c}", c = quote_literal(collation)));
    }
    if let Some(owner) = owner {
        statement.push_str(&format!(" OWNER {}", quote_ident(owner)));
    }
    statement.push(';');
    Ok(statement)
}

#[tauri::command]
pub async fn create_postgres_database(name: String, owner: Option<String>) -> Result<String, String> {
    let _lock = POSTGRES_DATA_LOCK.try_lock()?;
    let name = sql::validate_database_name(&name)?;
    sql::ensure_user_database(&name)?;
    let owner = match owner.as_deref().map(str::trim).filter(|o| !o.is_empty()) {
        Some(o) => Some(sql::validate_role_name(o)?),
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        pg::prepare_client()?;
        let statement = create_database_statement(&name, owner.as_deref())?;
        pg::query("postgres", &statement)?;
        Ok(format!("Database '{name}' created"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn drop_postgres_database(name: String) -> Result<String, String> {
    let _lock = POSTGRES_DATA_LOCK
        .try_lock()
        .map_err(|_| "Another database operation is in progress.")?;
    let name = sql::validate_database_name(&name)?;
    sql::ensure_user_database(&name)?;
    tauri::async_runtime::spawn_blocking(move || {
        pg::prepare_client()?;
        pg::query("postgres", &format!("DROP DATABASE {} WITH (FORCE);", quote_ident(&name)))?;
        Ok(format!("Database '{name}' dropped"))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Roles
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PostgresRole {
    pub name: String,
    pub can_login: bool,
    pub superuser: bool,
    pub create_db: bool,
    pub has_password: bool,
}

#[tauri::command]
pub async fn list_postgres_roles() -> Result<Vec<PostgresRole>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        pg::prepare_client()?;
        let raw = pg::query(
            "postgres",
            "SELECT rolname, rolcanlogin, rolsuper, rolcreatedb, rolpassword IS NOT NULL \
             FROM pg_authid WHERE rolname NOT LIKE 'pg\\_%' ORDER BY rolname;",
        )?;
        Ok(raw
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                let c: Vec<&str> = line.split('\t').collect();
                let flag = |i: usize| c.get(i).is_some_and(|v| *v == "t");
                PostgresRole {
                    name: c.first().copied().unwrap_or("").to_string(),
                    can_login: flag(1),
                    superuser: flag(2),
                    create_db: flag(3),
                    has_password: flag(4),
                }
            })
            .collect())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn create_postgres_role(
    name: String,
    password: String,
    superuser: bool,
    create_db: bool,
) -> Result<String, String> {
    let _lock = POSTGRES_DATA_LOCK.try_lock()?;
    let name = sql::validate_role_name(&name)?;
    sql::validate_secret(&password)?;
    tauri::async_runtime::spawn_blocking(move || {
        pg::prepare_client()?;
        let mut statement = format!("CREATE ROLE {} LOGIN", quote_ident(&name));
        if !password.is_empty() {
            statement.push_str(&format!(" PASSWORD {}", quote_literal(&password)));
        }
        statement.push_str(if superuser { " SUPERUSER" } else { " NOSUPERUSER" });
        statement.push_str(if create_db { " CREATEDB" } else { " NOCREATEDB" });
        statement.push(';');
        pg::query("postgres", &statement)?;
        Ok(format!("Role '{name}' created"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn drop_postgres_role(name: String) -> Result<String, String> {
    let _lock = POSTGRES_DATA_LOCK.try_lock()?;
    let name = sql::validate_role_name(&name)?;
    sql::ensure_deletable_role(&name)?;
    tauri::async_runtime::spawn_blocking(move || {
        pg::prepare_client()?;
        pg::query("postgres", &format!("DROP ROLE {};", quote_ident(&name)))?;
        Ok(format!("Role '{name}' dropped"))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn set_postgres_role_password(name: String, password: String) -> Result<String, String> {
    let _lock = POSTGRES_DATA_LOCK.try_lock()?;
    let name = sql::validate_role_name(&name)?;
    sql::validate_secret(&password)?;
    tauri::async_runtime::spawn_blocking(move || {
        pg::prepare_client()?;
        let value = if password.is_empty() { "NULL".to_string() } else { quote_literal(&password) };
        pg::query("postgres", &format!("ALTER ROLE {} PASSWORD {};", quote_ident(&name), value))?;
        Ok(format!("Password updated for '{name}'"))
    })
    .await
    .map_err(|e| e.to_string())?
}

// ---------------------------------------------------------------------------
// Backups
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct PostgresBackup {
    pub name: String,
    pub size_bytes: u64,
    pub modified: u64,
}

fn timestamp() -> Result<u128, String> {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .map_err(|e| format!("Failed to generate backup timestamp: {e}"))
}

/// Back up one database (`Some`) or the whole cluster (`None`) to
/// `<user_data>/backups/postgres/`.
#[tauri::command]
pub async fn backup_postgres_database(database: Option<String>) -> Result<String, String> {
    let database = match database.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => Some(sql::validate_database_name(d)?),
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = POSTGRES_DATA_LOCK.try_lock().map_err(|_| "Another database operation is in progress.")?;
        pg::prepare_client()?;
        let stamp = timestamp()?;
        let (mut command, file) = match &database {
            Some(db) => {
                let mut cmd = pg::pg_dump_command()?;
                // --create makes the dump restorable without choosing a target.
                cmd.args(["--clean", "--if-exists", "--create", "-d", db.as_str()]);
                (cmd, pg::backups_dir().join(format!("{db}_{stamp}.sql")))
            }
            None => (pg::pg_dumpall_command()?, pg::backups_dir().join(format!("postgres_all_{stamp}.sql"))),
        };
        command.args(["--no-password"]);
        crate::utils::database_io::dump(command, &file)?;
        Ok(format!("PostgreSQL backup created: {}", file.display()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn list_postgres_backups() -> Result<Vec<PostgresBackup>, String> {
    let mut backups = Vec::new();
    if let Ok(entries) = std::fs::read_dir(pg::backups_dir()) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if !name.ends_with(".sql") {
                continue;
            }
            if let Ok(meta) = entry.metadata() {
                backups.push(PostgresBackup {
                    name,
                    size_bytes: meta.len(),
                    modified: meta
                        .modified()
                        .ok()
                        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                });
            }
        }
    }
    backups.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.name.cmp(&a.name)));
    Ok(backups)
}

fn backup_path(name: &str) -> Result<std::path::PathBuf, String> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") || !name.ends_with(".sql") {
        return Err("Invalid backup name".into());
    }
    Ok(pg::backups_dir().join(name))
}

#[tauri::command]
pub async fn delete_postgres_backup(name: String) -> Result<String, String> {
    let path = backup_path(&name)?;
    std::fs::remove_file(&path).map_err(|e| format!("Could not delete backup: {e}"))?;
    Ok(format!("Backup '{name}' deleted"))
}

/// Restore a plain-SQL dump. With `database` the target is created when it is
/// missing and the script runs inside it; without it the script runs against
/// the `postgres` database (dumps made with `--create` select their own).
#[tauri::command]
pub async fn restore_postgres_from_file(path: String, database: Option<String>) -> Result<String, String> {
    let source = match path.strip_prefix("~backup:") {
        Some(name) => backup_path(name)?,
        None => std::path::PathBuf::from(&path),
    };
    let database = match database.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => {
            let d = sql::validate_database_name(d)?;
            sql::ensure_user_database(&d)?;
            Some(d)
        }
        None => None,
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _lock = POSTGRES_DATA_LOCK.try_lock().map_err(|_| "Another database operation is in progress.")?;
        if !source.is_file() {
            return Err("The selected file does not exist".to_string());
        }
        if source.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() != Some("sql") {
            return Err("Only plain .sql dumps can be restored".to_string());
        }
        pg::prepare_client()?;

        let target = database.clone().unwrap_or_else(|| "postgres".to_string());
        if let Some(db) = &database {
            let exists = pg::query(
                "postgres",
                &format!("SELECT 1 FROM pg_database WHERE datname = {};", quote_literal(db)),
            )?;
            if exists.trim().is_empty() {
                pg::query("postgres", &create_database_statement(db, None)?)?;
            }
        }

        let input = std::fs::File::open(&source).map_err(|e| format!("Could not open the file: {e}"))?;
        let output = pg::psql_command(&target)?
            .stdin(std::process::Stdio::from(input))
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .output()
            .map_err(|e| format!("Could not run psql: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "Restore failed: {}",
                sql::first_error(&String::from_utf8_lossy(&output.stderr))
            ));
        }
        Ok(format!("Restore completed into '{target}'"))
    })
    .await
    .map_err(|e| e.to_string())?
}
