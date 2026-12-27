use super::operation::{Operation, Update, stop_child};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn ensure_service() -> Result<(), String> {
    if super::account_transport::is_cloud()? {
        return Ok(());
    }
    local_service()
}

#[cfg(not(debug_assertions))]
fn local_service() -> Result<(), String> {
    Err("Local test accounts are unavailable in a production package.".into())
}

#[cfg(debug_assertions)]
fn local_service() -> Result<(), String> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 43861));
    if TcpStream::connect_timeout(&address, Duration::from_millis(250)).is_ok() {
        return Ok(());
    }
    #[derive(Deserialize)]
    struct Service {
        node: PathBuf,
        server: PathBuf,
    }
    let config = std::env::current_exe()
        .map_err(|err| err.to_string())?
        .with_file_name("service.json");
    let service: Service = serde_json::from_slice(
        &fs::read(config)
            .map_err(|_| "Run Start-Skyline.ps1 once to configure the local account service.")?,
    )
    .map_err(|err| err.to_string())?;
    let root = service.server.parent().ok_or("Invalid service path.")?;
    let local = root.join(".local");
    fs::create_dir_all(&local).map_err(|err| err.to_string())?;
    Command::new(service.node)
        .arg(&service.server)
        .current_dir(root)
        .env("SKYLINE_PORT", "43861")
        .env("SKYLINE_DATA_DIR", &local)
        .creation_flags(CREATE_NO_WINDOW)
        .stdin(Stdio::null())
        .stdout(File::create(local.join("test-mail.log")).map_err(|err| err.to_string())?)
        .stderr(File::create(local.join("server-errors.log")).map_err(|err| err.to_string())?)
        .spawn()
        .map_err(|err| format!("Cannot start the local Skyline service: {err}"))?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if TcpStream::connect_timeout(&address, Duration::from_millis(250)).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(150));
    }
    Err("The local account service did not start. See .local/server-errors.log.".into())
}

#[derive(Clone, Deserialize)]
pub struct Account {
    pub username: String,
    pub version: String,
    #[serde(default, rename = "accountId")]
    pub account_id: Option<uuid::Uuid>,
}

impl Account {
    pub fn storage_key(&self) -> String {
        self.account_id
            .map(|id| id.to_string())
            .unwrap_or_else(|| self.username.to_ascii_lowercase())
    }
}

#[derive(Deserialize)]
pub struct Build {
    pub client: PathBuf,
    ctl: PathBuf,
    resources: PathBuf,
    instances: PathBuf,
    #[serde(default)]
    developer_singleplayer: bool,
}

#[derive(Deserialize)]
pub struct Login {
    pub username: String,
    pub token: String,
    #[serde(default, rename = "accountId")]
    pub account_id: Option<uuid::Uuid>,
    #[serde(default, rename = "refreshToken")]
    pub refresh_token: Option<String>,
    #[serde(default, rename = "expiresIn")]
    pub expires_in: Option<u64>,
}

pub fn api(
    path: &str,
    body: serde_json::Value,
    token: Option<&str>,
) -> Result<serde_json::Value, String> {
    if super::account_transport::is_cloud()? {
        return super::account_transport::post(path, body, token);
    }
    local_api(path, body, token)
}

pub fn launch_skin(token: &str) -> serde_json::Value {
    let body = serde_json::json!({"action":"skin.get","payload":{}});
    let result = match super::account_transport::is_cloud() {
        Ok(true) => super::account_transport::post_with_timeout(
            "/api/desktop/data",
            body,
            Some(token),
            Duration::from_secs(2),
        ),
        Ok(false) => local_api("/api/desktop/data", body, Some(token)),
        Err(_) => return serde_json::Value::Null,
    };
    result.unwrap_or_default()
}

#[cfg(not(debug_assertions))]
fn local_api(_: &str, _: serde_json::Value, _: Option<&str>) -> Result<serde_json::Value, String> {
    Err("Local test accounts are unavailable in a production package.".into())
}

#[cfg(debug_assertions)]
fn local_api(
    path: &str,
    body: serde_json::Value,
    token: Option<&str>,
) -> Result<serde_json::Value, String> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 43861));
    let timeout = Duration::from_secs(12);
    let mut stream = TcpStream::connect_timeout(&address, timeout).map_err(|_| {
        "Start the local Skyline service using Start-Skyline.ps1, then try again.".to_owned()
    })?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    let body = body.to_string();
    let auth = token
        .map(|value| format!("Authorization: Bearer {value}\r\n"))
        .unwrap_or_default();
    write!(stream, "POST {path} HTTP/1.0\r\nHost: 127.0.0.1:43861\r\nContent-Type: application/json\r\n{auth}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).map_err(|err| err.to_string())?;
    let mut response = String::new();
    stream
        .take(1048576)
        .read_to_string(&mut response)
        .map_err(|err| err.to_string())?;
    let (headers, body) = response
        .split_once("\r\n\r\n")
        .ok_or("Invalid reply from Skyline.")?;
    let result: serde_json::Value =
        serde_json::from_str(body).map_err(|_| "Invalid account-service response.")?;
    if !headers.starts_with("HTTP/1.1 200 ") && !headers.starts_with("HTTP/1.0 200 ") {
        return Err(result
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Skyline could not complete this request.")
            .into());
    }
    Ok(result)
}

pub fn login(username: &str, password: &str, captcha_token: Option<&str>) -> Result<Login, String> {
    serde_json::from_value(api(
        "/api/desktop/login",
        serde_json::json!({"username":username,"password":password,"captchaToken":captcha_token}),
        None,
    )?)
    .map_err(|err| err.to_string())
}

pub fn refresh(refresh_token: &str) -> Result<Option<Login>, String> {
    let (status, value) = super::account_transport::post_response(
        "/api/desktop/refresh",
        serde_json::json!({"refreshToken":refresh_token}),
        None,
    )?;
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(
            "Skyline could not restore your sign-in. Check your connection and retry.".into(),
        );
    }
    serde_json::from_value(value)
        .map(Some)
        .map_err(|_| "Skyline returned an invalid refreshed account session.".into())
}

pub fn account_for(token: &str, version: &str) -> Result<Account, String> {
    let result = api(
        "/api/desktop/launch",
        serde_json::json!({"version":version}),
        Some(token),
    )?;
    if super::account_transport::is_cloud()? {
        let account: Account =
            serde_json::from_value(result).map_err(|_| "Invalid Skyline account response.")?;
        if account.account_id.is_none() || account.version != version {
            return Err("Invalid Skyline launch identity.".into());
        }
        return Ok(account);
    }
    redeem(
        result
            .get("uri")
            .and_then(|v| v.as_str())
            .ok_or("No launch link returned.")?,
    )
}

pub fn installed_versions() -> Vec<String> {
    let config = match super::storage::root() {
        Ok(path) => path.join("versions.json"),
        Err(_) => return Vec::new(),
    };
    let mut versions: Vec<String> = fs::read(config)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<HashMap<String, Build>>(&bytes).ok())
        .unwrap_or_default()
        .into_keys()
        .filter(|version| load_build(version).is_ok())
        .collect();
    versions.sort_by(|a, b| b.cmp(a));
    versions
}

pub fn instance_folder(username: &str, version: &str) -> Result<PathBuf, String> {
    if !(3..=36).contains(&username.len())
        || !username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
    {
        return Err("Sign in with a valid Skyline account first.".into());
    }
    let folder = load_build(version)?
        .instances
        .join(username.to_ascii_lowercase());
    fs::create_dir_all(&folder).map_err(|err| err.to_string())?;
    Ok(folder)
}

pub fn redeem(link: &str) -> Result<Account, String> {
    if super::account_transport::is_cloud()? {
        return Err("Open Skyline and sign in to choose your Rust installation.".into());
    }
    let ticket = link
        .strip_prefix("skyline://play?ticket=")
        .filter(|value| {
            value.len() == 43
                && value
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
        })
        .ok_or("Use a fresh launch link from the Skyline website.")?;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, 43861));
    let timeout = Duration::from_secs(6);
    let mut stream = TcpStream::connect_timeout(&address, timeout).map_err(|_| {
        "The Skyline website is not running. Start it before opening the launcher.".to_owned()
    })?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|err| err.to_string())?;
    let body = serde_json::json!({ "ticket": ticket }).to_string();
    write!(
        stream,
        "POST /api/desktop/redeem HTTP/1.0\r\nHost: 127.0.0.1:43861\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        body.len(),
        body
    )
    .map_err(|err| format!("Could not send the Skyline launch ticket. {err}"))?;
    let mut response = String::new();
    stream
        .take(32768)
        .read_to_string(&mut response)
        .map_err(|err| format!("The Skyline website did not respond. {err}"))?;
    let (headers, body) = response
        .split_once("\r\n\r\n")
        .ok_or("Invalid reply from Skyline.")?;
    if !headers.starts_with("HTTP/1.1 200 ") && !headers.starts_with("HTTP/1.0 200 ") {
        return Err(
            "That launch link is no longer valid. Request a fresh link from Skyline.".into(),
        );
    }
    let account: Account =
        serde_json::from_str(body).map_err(|err| format!("Invalid Skyline reply. {err}"))?;
    if !(3..=16).contains(&account.username.len())
        || !account
            .username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err("The account has an invalid player name.".into());
    }
    Ok(account)
}

pub fn load_build(version: &str) -> Result<Build, String> {
    let config = super::storage::root()?.join("versions.json");
    let contents = fs::read(&config)
        .map_err(|err| format!("Cannot read the Skyline version catalog. {err}"))?;
    let mut catalog: HashMap<String, Build> = serde_json::from_slice(&contents)
        .map_err(|err| format!("Invalid Skyline version catalog. {err}"))?;
    let build = catalog
        .remove(version)
        .ok_or("That version is not installed in Skyline.")?;
    if !build.client.is_file()
        || !build.ctl.is_file()
        || !build.resources.join("horizon-resources.json").is_file()
        || !super::sound_assets::ready(&build.resources)
    {
        return Err("This version needs matching local game resources and sounds. Prepare its game files in Skyline.".into());
    }
    Ok(build)
}

pub fn singleplayer_only(version: &str) -> bool {
    load_build(version).is_ok_and(|build| build.developer_singleplayer)
}

pub fn default_skin() -> Option<String> {
    use base64::Engine;
    for version in installed_versions() {
        let build = load_build(&version).ok()?;
        let path = build
            .resources
            .join("assets/minecraft/textures/entity/player/wide/steve.png");
        if let Ok(bytes) = fs::read(path) {
            if bytes.len() <= 65536 && bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                return Some(base64::engine::general_purpose::STANDARD.encode(bytes));
            }
        }
    }
    None
}

#[derive(Deserialize, Serialize)]
struct GameProcess {
    pid: u32,
    started: u64,
    executable: PathBuf,
}

fn process_record(pid: u32) -> Option<GameProcess> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};
    let pid = Pid::from_u32(pid);
    let mut system = System::new();
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::everything(),
    );
    let process = system.process(pid)?;
    let executable = process.exe()?.to_path_buf();
    let name = executable.file_name()?.to_str()?;
    if !name.eq_ignore_ascii_case("Skyline-Client.exe")
        && !name.eq_ignore_ascii_case("horizon-client.exe")
    {
        return None;
    }
    Some(GameProcess {
        pid: pid.as_u32(),
        started: process.start_time(),
        executable,
    })
}

fn recorded_game(home: &Path) -> Option<u32> {
    let bytes = fs::read(home.join("skyline-process.json")).ok()?;
    let saved: GameProcess = serde_json::from_slice(&bytes).ok()?;
    let current = process_record(saved.pid)?;
    (current.started == saved.started
        && current
            .executable
            .to_string_lossy()
            .eq_ignore_ascii_case(&saved.executable.to_string_lossy()))
    .then_some(current.pid)
}

pub fn play(
    account: &Account,
    build: &Build,
    installation: Option<&str>,
    skin: &serde_json::Value,
    home_override: Option<&Path>,
    server_address: Option<&str>,
    operation: &Operation,
    progress: impl Fn(Update<'_>),
    ready: impl Fn(u32),
) -> Result<String, String> {
    operation.check()?;
    let mut home = build.instances.join(account.storage_key());
    if let Some(id) = installation {
        let id = uuid::Uuid::parse_str(id).map_err(|_| "Invalid installation identifier.")?;
        home = home.join("installations").join(id.to_string());
    }
    if let Some(folder) = home_override {
        home = folder.to_path_buf();
    }
    // Older clients have no --game-dir argument. Record the process identity so
    // restarting the launcher cannot open their world folder a second time.
    if let Some(pid) = recorded_game(&home) {
        ready(pid);
        return Ok(
            "This installation is already open. Switch to the Skyline game window to continue."
                .into(),
        );
    }
    // A slow first startup must not create a second game for the same world folder.
    {
        use sysinfo::{ProcessesToUpdate, System};
        let mut system = System::new();
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            sysinfo::ProcessRefreshKind::nothing()
                .with_exe(sysinfo::UpdateKind::OnlyIfNotSet)
                .with_cmd(sysinfo::UpdateKind::OnlyIfNotSet),
        );
        let already_running = system.processes().values().find(|process| {
            let client = process
                .exe()
                .and_then(|p| p.file_name())
                .and_then(|p| p.to_str())
                .is_some_and(|name| {
                    name.eq_ignore_ascii_case("Skyline-Client.exe")
                        || name.eq_ignore_ascii_case("horizon-client.exe")
                });
            client
                && process.cmd().windows(2).any(|args| {
                    args[0] == "--game-dir"
                        && args[1]
                            .to_string_lossy()
                            .eq_ignore_ascii_case(&home.to_string_lossy())
                })
        });
        if let Some(process) = already_running {
            ready(process.pid().as_u32());
            return Ok(
                "This installation is already open. Switch to the Skyline game window to continue."
                    .into(),
            );
        }
    }
    fs::create_dir_all(&home)
        .map_err(|err| format!("Cannot create the local game folder. {err}"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| err.to_string())?
        .as_millis();
    let control = home.join(format!("control-{timestamp}.sock"));
    let log_path = home.join("skyline-launch.log");
    let log = File::create(&log_path).map_err(|err| err.to_string())?;
    let stderr = log.try_clone().map_err(|err| err.to_string())?;

    let mut launch = home_command(&build.client, &home);
    launch
        .creation_flags(CREATE_NO_WINDOW)
        .env("SKYLINE_NATIVE_BRANDING", "1")
        .env("SKYLINE_VISIBLE_STARTUP", "1")
        .env_remove("HORIZON_OFFLINE_SKIN")
        .env_remove("HORIZON_OFFLINE_SKIN_MODEL");
    if let Some(png) = skin.get("png").and_then(|v| v.as_str()) {
        use base64::Engine;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(png)
            .map_err(|_| "Invalid Skyline skin data.")?;
        if bytes.len() > 65536 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("Invalid Skyline PNG skin.".into());
        }
        let skin_path = home.join("skyline-skin.png");
        fs::write(&skin_path, bytes).map_err(|e| e.to_string())?;
        launch.env("HORIZON_OFFLINE_SKIN", skin_path).env(
            "HORIZON_OFFLINE_SKIN_MODEL",
            if skin.get("model").and_then(|v| v.as_str()) == Some("slim") {
                "slim"
            } else {
                "classic"
            },
        );
    }
    launch
        .arg("--resources")
        .arg(&build.resources)
        .arg("--control-socket")
        .arg(&control);
    if account.version != "26.3" {
        launch.arg("--game-dir").arg(&home);
    }
    if let Some(address) = server_address {
        launch.arg("--server").arg(address);
    }
    // Seed modest first-run defaults only. Later launches keep the player's
    // chosen chunk distance and window settings instead of resetting them.
    if !home.join("options.txt").is_file() {
        launch.args([
            "--render-distance",
            "4",
            "--width",
            "1280",
            "--height",
            "720",
        ]);
    }
    let player_name =
        super::player_name::for_launch(&home, &account.username, server_address.is_some())?;
    launch
        .args(["--name", &player_name])
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(stderr);
    if build.developer_singleplayer {
        launch.arg("--developer-single-player");
    }
    operation.check()?;
    progress(Update::Launch {
        message: "Starting the Rust client…",
        step: 2,
    });
    let mut child = launch
        .spawn()
        .map_err(|err| format!("Cannot start the Rust client. {err}"))?;
    let pid = child.id();
    if let Some(game) = process_record(pid) {
        if let Ok(bytes) = serde_json::to_vec(&game) {
            // Keep the restart guard even if this client is still loading.
            let _ = fs::write(home.join("skyline-process.json"), bytes);
        }
    }
    // Older helpers stop waiting after five minutes even while the client is
    // still loading. Track the actual process until its control endpoint opens.
    let deadline = Instant::now() + Duration::from_secs(600);
    let mut reported = "";
    while Instant::now() < deadline {
        operation.check_child(&mut child)?;
        if let Some(status) = child.try_wait().map_err(|err| err.to_string())? {
            return Err(format!(
                "The Skyline game closed during startup ({status}). See {}.",
                log_path.display()
            ));
        }
        let output = fs::read_to_string(&log_path).unwrap_or_default();
        let (step, message) = if output.contains("pipelines ready") {
            (4, "Opening the game window…")
        } else if output.contains("resources loaded") {
            (4, "Starting the game renderer…")
        } else if output.contains("load items") || output.contains("load collision+motion") {
            (3, "Finishing game resource setup…")
        } else if output.contains("load pack tables") || output.contains("load core tables") {
            (3, "Loading remaining game data…")
        } else if output.contains("starting the tick's helper threads")
            || output.contains("load assets")
        {
            (3, "Loading game assets and data…")
        } else {
            (2, "Starting the Rust client…")
        };
        if message != reported {
            progress(Update::Launch { message, step });
            reported = message;
        }
        if control.is_file() {
            let ready_state = home_command(&build.ctl, &home)
                .creation_flags(CREATE_NO_WINDOW)
                .arg("--socket")
                .arg(&control)
                .args(["--timeout", "1", "state"])
                .stdin(Stdio::null())
                .output()
                .ok()
                .filter(|reply| reply.status.success())
                .and_then(|reply| serde_json::from_slice::<serde_json::Value>(&reply.stdout).ok());
            if ready_state
                .as_ref()
                .is_some_and(|state| state.get("menu").is_some() || state.get("player").is_some())
            {
                operation.check_child(&mut child)?;
                progress(Update::Launch {
                    message: "Game is open.",
                    step: 5,
                });
                ready(pid);
                return Ok(if server_address.is_some() {
                    "Game is open. Check the game window for the server connection."
                } else {
                    "Game is open. Choose singleplayer or multiplayer in the game menu."
                }
                .into());
            }
        }
        thread::sleep(Duration::from_millis(350));
    }
    stop_child(&mut child);
    Err(format!(
        "The game did not finish starting in ten minutes. See {}.",
        log_path.display()
    ))
}

fn home_command(program: &Path, home: &Path) -> Command {
    let mut command = Command::new(program);
    command
        .current_dir(home)
        .env("HORIZON_HOME", home)
        .env("HORIZON_LAUNCHER_HOME", home.join("launcher"))
        .env("XDG_DATA_HOME", home.join("xdg-data"))
        .env("XDG_CONFIG_HOME", home.join("xdg-config"))
        .env("HORIZON_LAUNCHER_TRASH", home.join("trash"))
        .env("HORIZON_LAUNCHER_CLIPBOARD", home.join("clipboard"))
        .env("HORIZON_LAUNCHER_DESKTOP", home.join("desktop"))
        .env("HORIZON_LAUNCHER_NO_SELF_UPDATE", "1")
        .env_remove("HORIZON_NO_AUDIO");
    command
}

pub fn game_icon(build: &Build, home: &Path) -> Option<PathBuf> {
    let png = fs::read(build.resources.join("pack.png")).ok()?;
    if png.len() < 24 || png.len() > 1048576 || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let width = u32::from_be_bytes(png[16..20].try_into().ok()?);
    let height = u32::from_be_bytes(png[20..24].try_into().ok()?);
    if !(1..=256).contains(&width) || !(1..=256).contains(&height) {
        return None;
    }
    let mut ico = vec![
        0,
        0,
        1,
        0,
        1,
        0,
        width as u8,
        height as u8,
        0,
        0,
        1,
        0,
        32,
        0,
    ];
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(&png);
    let path = home.join("skyline-game.ico");
    fs::write(&path, ico).ok()?;
    Some(path)
}
