// Developer services next to Apache/MySQL/PostgreSQL:
//  - Redis (or Valkey), MongoDB and Mailpit as managed local processes
//  - Node.js projects: run any command (`npm run dev`, `node server.js`, ...)
//    in a project folder with a port, live log and an optional `.test` domain
//    that Apache reverse-proxies to the app.
//
// Server binaries come from the system (PATH) or from
// `<data>/tools/bin`, which is where a downloaded `mailpit` can be dropped.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::utils::managed::{self, SpawnOptions};
use crate::utils::paths::{find_in_path, get_user_data_root, user_config_dir};
use crate::utils::process::create_hidden_command;

fn tools_bin_dir() -> PathBuf {
    get_user_data_root().join("tools").join("bin")
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let local = tools_bin_dir().join(name);
    if local.is_file() {
        return Some(local);
    }
    find_in_path(name)
}

// ---------------------------------------------------------------------------
// Redis / MongoDB / Mailpit
// ---------------------------------------------------------------------------

struct Def {
    id: &'static str,
    name: &'static str,
    bins: &'static [&'static str],
    port: u16,
    web_port: Option<u16>,
    install: &'static str,
}

const DEFS: &[Def] = &[
    Def {
        id: "redis",
        name: "Redis",
        bins: &["redis-server", "valkey-server"],
        port: 6379,
        web_port: None,
        install: "Install `redis` (Debian/Ubuntu: redis-server, Fedora/Arch: redis or valkey).",
    },
    Def {
        id: "mongodb",
        name: "MongoDB",
        bins: &["mongod"],
        port: 27017,
        web_port: None,
        install: "Install MongoDB Community (`mongodb-org` from MongoDB's repository, or `mongodb-bin` from the AUR).",
    },
    Def {
        id: "mailpit",
        name: "Mailpit",
        bins: &["mailpit"],
        port: 1025,
        web_port: Some(8025),
        install: "Install `mailpit`, or download the binary from github.com/axllent/mailpit and put it in ~/.local/share/linuxdevstackbox/tools/bin.",
    },
];

fn def(id: &str) -> Result<&'static Def, String> {
    DEFS.iter().find(|d| d.id == id).ok_or_else(|| format!("Unknown service '{id}'"))
}

fn binary_of(d: &Def) -> Option<PathBuf> {
    d.bins.iter().find_map(|b| find_tool(b))
}

fn data_dir_of(d: &Def) -> PathBuf {
    let p = get_user_data_root().join(format!("{}-data", d.id));
    let _ = std::fs::create_dir_all(&p);
    p
}

/// Command-line arguments, pure so they can be unit-tested.
fn service_args(id: &str, port: u16, data: &Path) -> Vec<String> {
    let data = data.to_string_lossy().into_owned();
    match id {
        "redis" => vec![
            "--port".into(), port.to_string(),
            "--bind".into(), "127.0.0.1".into(),
            "--dir".into(), data,
            "--daemonize".into(), "no".into(),
            "--save".into(), "60 1000".into(),
        ],
        "mongodb" => vec![
            "--dbpath".into(), data,
            "--bind_ip".into(), "127.0.0.1".into(),
            "--port".into(), port.to_string(),
        ],
        "mailpit" => vec![
            "--listen".into(), "127.0.0.1:8025".into(),
            "--smtp".into(), format!("127.0.0.1:{port}"),
            "--database".into(), format!("{data}/mailpit.db"),
        ],
        _ => vec![],
    }
}

fn versions() -> &'static Mutex<HashMap<String, Option<String>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn version_of(bin: &Path) -> Option<String> {
    let key = bin.to_string_lossy().into_owned();
    if let Some(v) = versions().lock().ok()?.get(&key) {
        return v.clone();
    }
    let out = create_hidden_command(&key).arg("--version").output().ok();
    let version = out.and_then(|o| {
        String::from_utf8_lossy(&o.stdout).lines().next().map(|l| l.chars().take(80).collect::<String>())
    });
    if let Ok(mut cache) = versions().lock() {
        cache.insert(key, version.clone());
    }
    version
}

#[derive(Serialize)]
pub struct DevService {
    pub id: String,
    pub name: String,
    pub installed: bool,
    pub running: bool,
    pub pid: Option<u32>,
    pub port: u16,
    pub web_url: Option<String>,
    pub version: Option<String>,
    pub install_hint: String,
}

#[tauri::command]
pub async fn list_dev_services() -> Result<Vec<DevService>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        DEFS.iter()
            .map(|d| {
                let bin = binary_of(d);
                let pid = managed::running_pid(d.id);
                DevService {
                    id: d.id.into(),
                    name: d.name.into(),
                    installed: bin.is_some(),
                    running: pid.is_some(),
                    pid,
                    port: d.port,
                    web_url: d.web_port.map(|p| format!("http://127.0.0.1:{p}/")),
                    version: bin.as_deref().and_then(version_of),
                    install_hint: d.install.into(),
                }
            })
            .collect()
    })
    .await
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn start_dev_service(id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = def(&id)?;
        let bin = binary_of(d).ok_or_else(|| format!("{} is not installed. {}", d.name, d.install))?;
        if managed::running_pid(d.id).is_some() {
            return Ok(true);
        }
        for port in std::iter::once(d.port).chain(d.web_port) {
            if managed::port_in_use(port) {
                return Err(format!(
                    "Port {port} is already in use (another {} or a system service). Stop it first.",
                    d.name
                ));
            }
        }
        let mut command = create_hidden_command(&bin.to_string_lossy());
        command.args(service_args(d.id, d.port, &data_dir_of(d)));
        managed::spawn(command, SpawnOptions { key: d.id, cwd: None, envs: vec![] })?;
        // Wait for the listening port so the UI shows a usable service.
        for _ in 0..40 {
            if managed::port_in_use(d.port) {
                return Ok(true);
            }
            if managed::running_pid(d.id).is_none() {
                return Err(format!("{} exited during start-up.\n{}", d.name, managed::tail_log(d.id, 10)?));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err(format!("{} did not open port {} in time.", d.name, d.port))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn stop_dev_service(id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = def(&id)?;
        managed::stop(d.id, Duration::from_secs(8))?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Tail of a managed log. Keys: `redis`, `mongodb`, `mailpit`, `node-<id>`.
#[tauri::command]
pub async fn get_dev_log(key: String, lines: Option<usize>) -> Result<String, String> {
    managed::tail_log(&key, lines.unwrap_or(500).min(5000))
}

#[tauri::command]
pub async fn clear_dev_log(key: String) -> Result<bool, String> {
    managed::clear_log(&key);
    Ok(true)
}

// ---------------------------------------------------------------------------
// Node.js projects
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeApp {
    pub id: String,
    pub name: String,
    pub path: String,
    pub command: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub domain: Option<String>,
}

#[derive(Serialize)]
pub struct NodeAppInfo {
    #[serde(flatten)]
    pub app: NodeApp,
    pub running: bool,
    pub pid: Option<u32>,
    pub listening: bool,
}

static NODE_APPS_LOCK: Mutex<()> = Mutex::new(());

fn node_apps_path() -> PathBuf {
    user_config_dir().join("node-apps.json")
}

fn load_node_apps() -> Result<Vec<NodeApp>, String> {
    match std::fs::read_to_string(node_apps_path()) {
        Ok(text) if text.trim().is_empty() => Ok(vec![]),
        Ok(text) => serde_json::from_str(&text)
            .map_err(|e| format!("node-apps.json is damaged ({e}). Fix or remove it in the config folder.")),
        Err(_) => Ok(vec![]),
    }
}

fn save_node_apps(apps: &[NodeApp]) -> Result<(), String> {
    let path = node_apps_path();
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(apps).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    let mut dash = true;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
            dash = false;
        } else if !dash {
            out.push('-');
            dash = true;
        }
    }
    let trimmed = out.trim_matches('-');
    let base: String = trimmed.chars().take(32).collect();
    if base.is_empty() { "app".into() } else { base.trim_end_matches('-').to_string() }
}

fn app_key(id: &str) -> String {
    format!("node-{id}")
}

fn validate_app(name: &str, path: &str, command: &str, port: Option<u16>) -> Result<(String, String, String), String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err("Name must be 1-64 characters".into());
    }
    let command = command.trim();
    if command.is_empty() || command.len() > 1000 || command.contains('\0') || command.contains('\n') {
        return Err("Enter the command that starts the app (one line), e.g. npm run dev".into());
    }
    if matches!(port, Some(p) if p < 1024) {
        return Err("Port must be 1024 or higher".into());
    }
    let canonical = std::fs::canonicalize(path.trim())
        .map_err(|_| "Choose an existing project folder".to_string())?;
    if !canonical.is_dir() {
        return Err("Choose an existing project folder".into());
    }
    Ok((name.to_string(), canonical.to_string_lossy().into_owned(), command.to_string()))
}

fn app_info(app: NodeApp) -> NodeAppInfo {
    let pid = managed::running_pid(&app_key(&app.id));
    let listening = pid.is_some() && app.port.is_some_and(managed::port_in_use);
    NodeAppInfo { app, running: pid.is_some(), pid, listening }
}

#[tauri::command]
pub async fn list_node_apps() -> Result<Vec<NodeAppInfo>, String> {
    tauri::async_runtime::spawn_blocking(|| Ok(load_node_apps()?.into_iter().map(app_info).collect()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn save_node_app(
    id: Option<String>,
    name: String,
    path: String,
    command: String,
    port: Option<u16>,
) -> Result<NodeApp, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (name, path, command) = validate_app(&name, &path, &command, port)?;
        let _guard = NODE_APPS_LOCK.lock().map_err(|_| "Internal lock error")?;
        let mut apps = load_node_apps()?;
        if let Some(port) = port {
            if apps.iter().any(|a| a.port == Some(port) && Some(&a.id) != id.as_ref()) {
                return Err(format!("Port {port} is already assigned to another app."));
            }
        }
        match id {
            Some(id) => {
                let app = apps.iter_mut().find(|a| a.id == id).ok_or("The app no longer exists")?;
                if managed::running_pid(&app_key(&id)).is_some() {
                    return Err("Stop the app before editing it.".into());
                }
                app.name = name;
                app.path = path;
                app.command = command;
                if app.port != port {
                    if app.domain.is_some() {
                        return Err("Remove the domain before changing the port.".into());
                    }
                    app.port = port;
                }
                let updated = app.clone();
                save_node_apps(&apps)?;
                Ok(updated)
            }
            None => {
                let base = slug(&name);
                let mut id = base.clone();
                let mut n = 2;
                while apps.iter().any(|a| a.id == id) {
                    id = format!("{base}-{n}");
                    n += 1;
                }
                let app = NodeApp { id, name, path, command, port, domain: None };
                apps.push(app.clone());
                save_node_apps(&apps)?;
                Ok(app)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn remove_node_app(id: String) -> Result<bool, String> {
    let domain = {
        let id = id.clone();
        tauri::async_runtime::spawn_blocking(move || -> Result<Option<String>, String> {
            let _guard = NODE_APPS_LOCK.lock().map_err(|_| "Internal lock error")?;
            let mut apps = load_node_apps()?;
            let Some(app) = apps.iter().find(|a| a.id == id).cloned() else { return Ok(None) };
            managed::stop(&app_key(&id), Duration::from_secs(5))?;
            apps.retain(|a| a.id != id);
            save_node_apps(&apps)?;
            managed::clear_log(&app_key(&id));
            Ok(app.domain)
        })
        .await
        .map_err(|e| e.to_string())??
    };
    if let Some(domain) = domain {
        // Best effort: the app is gone either way.
        let _ = crate::commands::vhosts::remove_vhost(domain).await;
    }
    Ok(true)
}

fn login_shell() -> String {
    let shell = std::env::var("SHELL").unwrap_or_default();
    let base = Path::new(&shell).file_name().and_then(|s| s.to_str()).unwrap_or("");
    if ["bash", "zsh", "fish"].contains(&base) && Path::new(&shell).is_file() {
        shell
    } else {
        "/bin/sh".into()
    }
}

#[tauri::command]
pub async fn start_node_app(id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let app = load_node_apps()?.into_iter().find(|a| a.id == id).ok_or("The app no longer exists")?;
        let key = app_key(&id);
        if managed::running_pid(&key).is_some() {
            return Ok(true);
        }
        if !Path::new(&app.path).is_dir() {
            return Err(format!("The project folder no longer exists: {}", app.path));
        }
        if let Some(port) = app.port {
            if managed::port_in_use(port) {
                return Err(format!("Port {port} is already in use. Stop the program using it or pick another port."));
            }
        }
        // A login shell so version managers (nvm, fnm, volta) set up PATH like in a terminal.
        let shell = login_shell();
        let mut command = create_hidden_command(&shell);
        if shell.ends_with("/sh") {
            command.args(["-c", &app.command]);
        } else {
            command.args(["-l", "-c", &app.command]);
        }
        let mut envs = vec![
            ("NODE_ENV".to_string(), "development".to_string()),
            ("FORCE_COLOR".to_string(), "0".to_string()),
            ("BROWSER".to_string(), "none".to_string()),
        ];
        if let Some(port) = app.port {
            envs.push(("PORT".into(), port.to_string()));
        }
        managed::spawn(command, SpawnOptions { key: &key, cwd: Some(Path::new(&app.path)), envs })?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn stop_node_app(id: String) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        managed::stop(&app_key(&id), Duration::from_secs(6))?;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Attach or remove a `.test` domain: Apache reverse-proxies it to the app's port.
#[tauri::command]
pub async fn set_node_app_domain(id: String, domain: Option<String>, https: Option<bool>) -> Result<NodeApp, String> {
    let app = {
        let id = id.clone();
        tauri::async_runtime::spawn_blocking(move || {
            load_node_apps()?.into_iter().find(|a| a.id == id).ok_or_else(|| "The app no longer exists".to_string())
        })
        .await
        .map_err(|e| e.to_string())??
    };

    if let Some(old) = app.domain.clone() {
        crate::commands::vhosts::remove_vhost(old).await?;
    }
    let new_domain = match domain.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => {
            let port = app.port.ok_or("Set a port for the app before attaching a domain.")?;
            crate::commands::vhosts::add_proxy_vhost(d.to_string(), port, app.path.clone(), https).await?;
            Some(d.to_ascii_lowercase())
        }
        None => None,
    };

    tauri::async_runtime::spawn_blocking(move || {
        let _guard = NODE_APPS_LOCK.lock().map_err(|_| "Internal lock error")?;
        let mut apps = load_node_apps()?;
        let entry = apps.iter_mut().find(|a| a.id == id).ok_or("The app no longer exists")?;
        entry.domain = new_domain;
        let updated = entry.clone();
        save_node_apps(&apps)?;
        Ok(updated)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize, Debug, PartialEq)]
pub struct NodeProject {
    pub name: Option<String>,
    pub package_manager: String,
    pub scripts: Vec<String>,
    pub suggested_command: String,
}

/// Look at `package.json` and lockfiles to suggest a start command.
pub fn detect_project(dir: &Path) -> NodeProject {
    let manager = if dir.join("pnpm-lock.yaml").exists() {
        "pnpm"
    } else if dir.join("yarn.lock").exists() {
        "yarn"
    } else if dir.join("bun.lockb").exists() || dir.join("bun.lock").exists() {
        "bun"
    } else {
        "npm"
    };
    let json: Option<serde_json::Value> =
        std::fs::read_to_string(dir.join("package.json")).ok().and_then(|t| serde_json::from_str(&t).ok());
    let name = json.as_ref().and_then(|j| j.get("name")).and_then(|n| n.as_str()).map(str::to_string);
    let scripts: Vec<String> = json
        .as_ref()
        .and_then(|j| j.get("scripts"))
        .and_then(|s| s.as_object())
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default();
    let run = |script: &str| match (manager, script) {
        ("npm", "start") | ("yarn", "start") | ("pnpm", "start") => format!("{manager} start"),
        ("yarn", s) => format!("yarn {s}"),
        (m, s) => format!("{m} run {s}"),
    };
    let suggested_command = ["dev", "start", "serve"]
        .into_iter()
        .find(|s| scripts.iter().any(|x| x == s))
        .map(run)
        .or_else(|| {
            let main = json.as_ref().and_then(|j| j.get("main")).and_then(|m| m.as_str()).map(str::to_string);
            main.filter(|m| dir.join(m).is_file())
                .or_else(|| ["server.js", "index.js", "app.js", "main.js"].iter().find(|f| dir.join(f).is_file()).map(|f| f.to_string()))
                .map(|f| format!("node {f}"))
        })
        .unwrap_or_default();
    NodeProject { name, package_manager: manager.into(), scripts, suggested_command }
}

#[tauri::command]
pub async fn detect_node_project(path: String) -> Result<NodeProject, String> {
    let dir = std::fs::canonicalize(path.trim()).map_err(|_| "Choose an existing folder".to_string())?;
    if !dir.is_dir() {
        return Err("Choose an existing folder".into());
    }
    tauri::async_runtime::spawn_blocking(move || detect_project(&dir)).await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn pick_project_folder() -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        rfd::FileDialog::new()
            .set_title("Select project folder")
            .pick_folder()
            .map(|p| p.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Serialize)]
pub struct NodeInfo {
    pub node: Option<String>,
    pub npm: Option<String>,
    pub node_path: Option<String>,
}

#[tauri::command]
pub async fn get_node_info() -> Result<NodeInfo, String> {
    tauri::async_runtime::spawn_blocking(|| {
        // Ask a login shell so nvm/fnm/volta installs are found like in a terminal.
        let shell = login_shell();
        let probe = |expr: &str| -> Option<String> {
            let mut cmd = Command::new(&shell);
            if !shell.ends_with("/sh") {
                cmd.arg("-l");
            }
            let out = cmd.args(["-c", expr]).stdin(std::process::Stdio::null()).output().ok()?;
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            (out.status.success() && !text.is_empty()).then(|| text.lines().last().unwrap_or("").to_string())
        };
        NodeInfo {
            node: probe("node --version"),
            npm: probe("npm --version"),
            node_path: probe("command -v node"),
        }
    })
    .await
    .map_err(|e| e.to_string())
}

/// Stop every managed developer process (called when the app quits).
pub fn stop_all_dev_processes() {
    for d in DEFS {
        let _ = managed::stop(d.id, Duration::from_secs(4));
    }
    if let Ok(apps) = load_node_apps() {
        for app in apps {
            let _ = managed::stop(&app_key(&app.id), Duration::from_secs(4));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_safe_keys() {
        assert_eq!(slug("My Shop API!"), "my-shop-api");
        assert_eq!(slug("   "), "app");
        assert_eq!(slug("ÄÖ"), "app");
        assert!(managed::valid_key(&app_key(&slug("Something weird/..\\x"))));
    }

    #[test]
    fn service_arguments() {
        let a = service_args("redis", 6380, Path::new("/d"));
        assert!(a.windows(2).any(|w| w == ["--port", "6380"]));
        assert!(a.windows(2).any(|w| w == ["--bind", "127.0.0.1"]));
        let m = service_args("mailpit", 1025, Path::new("/d"));
        assert!(m.contains(&"127.0.0.1:8025".to_string()) && m.contains(&"127.0.0.1:1025".to_string()));
        let g = service_args("mongodb", 27017, Path::new("/d"));
        assert!(g.windows(2).any(|w| w == ["--bind_ip", "127.0.0.1"]));
    }

    #[test]
    fn app_validation() {
        let tmp = std::env::temp_dir();
        let p = tmp.to_string_lossy().into_owned();
        assert!(validate_app("x", &p, "npm start", Some(3000)).is_ok());
        assert!(validate_app("", &p, "npm start", None).is_err());
        assert!(validate_app("x", &p, "", None).is_err());
        assert!(validate_app("x", &p, "a\nb", None).is_err());
        assert!(validate_app("x", &p, "npm start", Some(80)).is_err());
        assert!(validate_app("x", "/definitely/not/here", "npm start", None).is_err());
    }

    #[test]
    fn project_detection() {
        let dir = std::env::temp_dir().join(format!("ldsb-detect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(detect_project(&dir).suggested_command, "");
        std::fs::write(dir.join("server.js"), "").unwrap();
        assert_eq!(detect_project(&dir).suggested_command, "node server.js");
        std::fs::write(dir.join("package.json"), r#"{"name":"demo","scripts":{"start":"node a.js","dev":"vite"}}"#).unwrap();
        let p = detect_project(&dir);
        assert_eq!((p.name.as_deref(), p.suggested_command.as_str(), p.package_manager.as_str()), (Some("demo"), "npm run dev", "npm"));
        std::fs::write(dir.join("yarn.lock"), "").unwrap();
        assert_eq!(detect_project(&dir).suggested_command, "yarn dev");
        std::fs::write(dir.join("package.json"), r#"{"scripts":{"start":"x"}}"#).unwrap();
        assert_eq!(detect_project(&dir).suggested_command, "yarn start");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
