//! Uses Horizon's existing signed distribution verifier and safe archive installer.
//! Installs native programs only. Game resources are read from a chosen local Minecraft library.
use super::{
    NativeVersion,
    operation::{Operation, Update, stop_child},
    runtime,
};
use base64::Engine;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

const HELPER_SHA256: &str = "a9fd7eb56c53dbd3900de914b30975d4db60fb8d299d921e366f9a91e7a2bc4e";
pub(crate) static OPERATIONS: Mutex<()> = Mutex::new(());
static CACHE: OnceLock<Mutex<Option<(Instant, Vec<NativeVersion>)>>> = OnceLock::new();

fn program_records() -> Result<PathBuf, String> {
    Ok(root()?.join("horizon-dist/skyline-native-programs.json"))
}
fn record_program(
    id: &str,
    version: &str,
    program: Option<&Path>,
    needs_build: bool,
) -> Result<(), String> {
    let path = program_records()?;
    let mut records: serde_json::Map<String, serde_json::Value> = match fs::read(&path) {
        Ok(bytes) => serde_json::from_slice(&bytes)
            .map_err(|_| "Skyline's native build record needs repair.")?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
        Err(e) => return Err(e.to_string()),
    };
    records.insert(
        id.into(),
        serde_json::json!({"version":version,"program":program,"needsBuild":needs_build}),
    );
    let temporary = path.with_extension("new.json");
    fs::write(
        &temporary,
        serde_json::to_vec_pretty(&records).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    fs::rename(temporary, path).map_err(|e| e.to_string())
}
pub fn program_for(id: &str, version: &str) -> Result<Option<PathBuf>, String> {
    let path = program_records()?;
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    let records: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|_| "Skyline's native build record needs repair.")?;
    let Some(record) = records
        .get(id)
        .filter(|r| r.get("version").and_then(|v| v.as_str()) == Some(version))
    else {
        return Ok(None);
    };
    if record.get("needsBuild").and_then(|v| v.as_bool()) == Some(true) {
        return Err(
            "Build this installation's native mods from Mods → Installed before playing.".into(),
        );
    }
    let Some(program) = record
        .get("program")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
    else {
        return Ok(None);
    };
    let program = fs::canonicalize(program)
        .map_err(|_| "The compiled native client is missing. Rebuild its mods.")?;
    let library = fs::canonicalize(root()?.join("horizon-dist")).map_err(|e| e.to_string())?;
    if !program.starts_with(library) || !program.is_file() {
        return Err("The native program is outside Skyline's build library.".into());
    }
    Ok(Some(program))
}
pub fn build_native(
    username: &str,
    id: &str,
    version: &str,
    trust: bool,
    backups: bool,
) -> Result<String, String> {
    if !trust {
        return Err(
            "Confirm the native-code permission before building installed native mods.".into(),
        );
    }
    if !allowed_tag(version)
        || !root()?
            .join("horizon-dist/versions")
            .join(version)
            .join("horizon-client.exe")
            .is_file()
    {
        return Err("This local pilot has no published matching SDK. Choose a prepared published Rust build for exact-build native mods.".into());
    }
    let _operation = OPERATIONS
        .lock()
        .map_err(|_| "The native library is busy.".to_owned())?;
    let (key, _) = instance_inner(username, id, version)?;
    let mut args = vec![
        "native-build",
        "--instance",
        &key,
        "--version",
        version,
        "--trust-native-code",
    ];
    if backups {
        args.push("--back-up-worlds");
    }
    run(&args, Duration::from_secs(7200))?;
    let rows = run(&["instance", "list"], Duration::from_secs(30))?;
    let built = rows
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|r| r.get("id").and_then(|v| v.as_str()) == Some(key.as_str()))
        })
        .and_then(|r| r.get("version"))
        .and_then(|v| v.as_str())
        .ok_or("The compiled instance version is missing.")?;
    if !allowed_tag(built) {
        return Err("The compiled client identifier is invalid.".into());
    }
    let program = root()?
        .join("horizon-dist/versions")
        .join(built)
        .join("horizon-client.exe");
    if !program.is_file() {
        return Err("The SDK build finished without a client at the expected native release path. See the native operation log.".into());
    }
    record_program(id, version, Some(&program), false)?;
    Ok(
        "Native mods compiled. This Skyline installation will launch its composed Rust client."
            .into(),
    )
}
pub fn use_base(id: &str, version: &str) -> Result<String, String> {
    let _operation = OPERATIONS
        .try_lock()
        .map_err(|_| "Wait for the current native operation to finish.".to_owned())?;
    record_program(id, version, None, false)?;
    Ok("This installation will use its base Rust client. Previously compiled native-code additions are not included; portable packages stay installed.".into())
}

fn root() -> Result<PathBuf, String> {
    super::storage::root()
}

pub(super) fn run(arguments: &[&str], timeout: Duration) -> Result<serde_json::Value, String> {
    run_with_operation(arguments, timeout, None)
}

fn run_with_operation(
    arguments: &[&str],
    timeout: Duration,
    operation: Option<&Operation>,
) -> Result<serde_json::Value, String> {
    let root = root()?;
    let helper = super::storage::package_root()?.join("tools/horizon-launcher.exe");
    let bytes = fs::read(&helper).map_err(|_| {
        "The verified Horizon release helper is missing from this Skyline package.".to_owned()
    })?;
    if hex::encode(Sha256::digest(&bytes)) != HELPER_SHA256 {
        return Err("The Rust release helper failed its integrity check. Restore the original Skyline package.".into());
    }
    drop(bytes);
    let home = root.join("horizon-dist");
    fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let log = if arguments.first() == Some(&"versions") {
        "skyline-catalog"
    } else {
        "skyline-command"
    };
    let stdout = home.join(format!("{log}.json"));
    let stderr = home.join(format!("{log}.log"));
    let mut command = Command::new(helper);
    command
        .creation_flags(0x08000000)
        .current_dir(&home)
        .arg("--json")
        .args(arguments)
        .env("HORIZON_HOME", home.join("game"))
        .env("HORIZON_LAUNCHER_HOME", &home)
        .env("XDG_DATA_HOME", home.join("xdg-data"))
        .env("XDG_CONFIG_HOME", home.join("xdg-config"))
        .env("HORIZON_LAUNCHER_TRASH", home.join("trash"))
        .env("HORIZON_LAUNCHER_CLIPBOARD", home.join("clipboard"))
        .env("HORIZON_LAUNCHER_DESKTOP", home.join("desktop"))
        .env("HORIZON_LAUNCHER_NO_SELF_UPDATE", "1")
        .env("HORIZON_NO_AUDIO", "1")
        .stdin(Stdio::null())
        .stdout(fs::File::create(&stdout).map_err(|e| e.to_string())?)
        .stderr(fs::File::create(&stderr).map_err(|e| e.to_string())?);
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start the Rust release helper: {e}"))?;
    let started = Instant::now();
    loop {
        if let Some(operation) = operation {
            operation.check_child(&mut child)?;
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(fs::read_to_string(&stderr)
                    .unwrap_or_else(|_| "The verified release operation failed.".into())
                    .chars()
                    .take(1800)
                    .collect());
            }
            let result = fs::read(&stdout).map_err(|e| e.to_string())?;
            if result.len() > 4 * 1024 * 1024 {
                return Err("The release response exceeds Skyline's size limit.".into());
            }
            return Ok(serde_json::from_slice(&result).unwrap_or(serde_json::Value::Null));
        }
        if started.elapsed() >= timeout {
            stop_child(&mut child);
            return Err(
                "The Rust release operation timed out. Try again when the connection is stable."
                    .into(),
            );
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

fn instance_inner(username: &str, id: &str, tag: &str) -> Result<(String, PathBuf), String> {
    let uuid = uuid::Uuid::parse_str(id).map_err(|_| "Choose a saved Skyline installation.")?;
    if !allowed_tag(tag) || runtime::load_build(tag).is_err() {
        return Err("Prepare this native Rust build before managing its content.".into());
    }
    let name = format!("Skyline-{username}-{uuid}");
    let rows = run(&["instance", "list"], Duration::from_secs(30))?;
    let existing = rows
        .as_array()
        .and_then(|rows| {
            rows.iter()
                .find(|row| row.get("name").and_then(|v| v.as_str()) == Some(name.as_str()))
        })
        .cloned();
    let row = match existing {
        Some(row) => row,
        None => run(&["instance", "create", &name], Duration::from_secs(30))?,
    };
    let key = row
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or("The native instance identifier is missing.")?
        .to_owned();
    if root()?
        .join("horizon-dist/versions")
        .join(tag)
        .join("horizon-client.exe")
        .is_file()
    {
        run(&["instance", "version", &key, tag], Duration::from_secs(90))?;
    }
    let home = row
        .get("home")
        .and_then(|v| v.as_str())
        .map(PathBuf::from)
        .ok_or("The native instance folder is missing.")?;
    let home = fs::canonicalize(home).map_err(|e| e.to_string())?;
    let base =
        fs::canonicalize(root()?.join("horizon-dist/game/instances")).map_err(|e| e.to_string())?;
    if !home.starts_with(base) {
        return Err("The native instance folder is outside Skyline's library.".into());
    }
    Ok((key, home))
}

pub fn instance_home(username: &str, id: &str, tag: &str) -> Result<PathBuf, String> {
    let _operation = OPERATIONS
        .lock()
        .map_err(|_| "The native library is busy.".to_owned())?;
    instance_inner(username, id, tag).map(|(_, home)| home)
}

pub fn mods(
    username: &str,
    action: &str,
    kind: &str,
    query: &str,
    project: Option<&str>,
    installation: Option<&str>,
    version: Option<&str>,
) -> Result<serde_json::Value, String> {
    if query.len() > 200 || !["mod", "resource", "shader", "modpack"].contains(&kind) {
        return Err("Choose a supported native content category.".into());
    }
    let _operation = OPERATIONS
        .lock()
        .map_err(|_| "The native library is busy.".to_owned())?;
    let instance_info = match (installation, version) {
        (Some(id), Some(tag)) => Some(instance_inner(username, id, tag)?),
        _ => None,
    };
    let instance = instance_info.as_ref().map(|(id, _)| id.clone());
    let mut args = match action {
        "search" => vec![
            "mods",
            "search",
            "--source",
            "horizon",
            "--everything",
            "--kind",
            kind,
        ],
        "installed" => vec!["mods", "list"],
        "install" | "remove" | "enable" | "disable" => {
            if instance.is_none() {
                return Err("Choose a prepared native installation first.".into());
            }
            let project = project
                .filter(|p| {
                    p.bytes().next().is_some_and(|c| c.is_ascii_alphanumeric())
                        && p.len() <= 100
                        && p.bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))
                })
                .ok_or("Choose a catalog project.")?;
            let mut args = vec!["mods", action, project];
            if action == "install" {
                args.extend(["--source", "horizon"]);
            }
            args
        }
        _ => return Err("Unknown native content action.".into()),
    };
    let mut portable = false;
    if action == "install" {
        let project = project.ok_or("Choose a native package.")?;
        let matches = run(
            &[
                "mods",
                "search",
                "--source",
                "horizon",
                "--everything",
                "--kind",
                kind,
                "--",
                project,
            ],
            Duration::from_secs(90),
        )?;
        portable = matches
            .as_array()
            .and_then(|rows| {
                rows.iter().find(|r| {
                    r.get("id").and_then(|v| v.as_str()) == Some(project)
                        || r.get("slug").and_then(|v| v.as_str()) == Some(project)
                })
            })
            .is_some_and(|r| r.get("built_for").and_then(|v| v.as_str()) == Some("Mod API 0.2"));
        if !portable
            && version.is_some_and(|v| {
                !root().is_ok_and(|root| {
                    root.join("horizon-dist/versions")
                        .join(v)
                        .join("horizon-client.exe")
                        .is_file()
                })
            })
        {
            return Err("This pilot supports portable Mod API 0.2 packages here. Exact-build native mods and content ports need their matching published Rust build.".into());
        }
    }
    if let Some(ref id) = instance {
        args.extend(["--instance", id]);
    }
    if action == "search" && !query.trim().is_empty() {
        args.extend(["--", query.trim()]);
    }
    let mut result = run(
        &args,
        Duration::from_secs(if action == "install" { 900 } else { 90 }),
    )?;
    if action == "install" && kind == "modpack" {
        let home = result
            .get("home")
            .and_then(|v| v.as_str())
            .map(PathBuf::from)
            .ok_or("The modpack's own profile folder was not returned.")?;
        let home = fs::canonicalize(home).map_err(|e| e.to_string())?;
        let packs = fs::canonicalize(root()?.join("horizon-dist/game/horizon-packs"))
            .map_err(|e| e.to_string())?;
        if !home.starts_with(packs) {
            return Err("The modpack folder is outside Skyline's verified package library.".into());
        }
        let (_, target) = instance_info.ok_or("Choose a native installation for this pack.")?;
        super::worlds::link_pack(&home, &target)?;
        if let Ok(record) = fs::read(
            home.parent()
                .ok_or("Invalid modpack folder.")?
                .join("pack.json"),
        ) {
            if let Ok(record) = serde_json::from_slice::<serde_json::Value>(&record) {
                if let Some(held) = record.get("held_off") {
                    result["heldOff"] = held.clone();
                }
            }
        }
        result["linkedToSkyline"] = serde_json::Value::Bool(true);
    }
    if ["install", "remove", "enable", "disable"].contains(&action) {
        if let (Some(id), Some(version)) = (installation, version) {
            let prior = fs::read(program_records()?)
                .ok()
                .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
                .is_some_and(|r| {
                    r.get(id).is_some_and(|r| {
                        r.get("program").is_some_and(|p| !p.is_null())
                            || r.get("needsBuild").and_then(|v| v.as_bool()) == Some(true)
                    })
                });
            if prior || (action == "install" && ((kind == "mod" && !portable) || kind == "modpack"))
            {
                record_program(id, version, None, true)?;
                result = serde_json::json!({"result":result,"requiresNativeBuild":true});
            }
        }
    }
    Ok(result)
}

#[derive(Deserialize)]
struct Release {
    tag: String,
    name: String,
    available_here: bool,
    installed: bool,
}

// Advisory version labels from records already accepted by the pinned helper. The helper
// independently verifies signatures and hashes again before installing any executable.
fn minecraft_versions() -> std::collections::HashMap<String, String> {
    let mut found = std::collections::HashMap::new();
    let Ok(root) = root() else { return found };
    let Ok(directories) = fs::read_dir(root.join("horizon-dist/dist")) else {
        return found;
    };
    for directory in directories.flatten() {
        let path = directory.path().join("releases.json");
        let Some(bytes) = fs::read(&path).ok().filter(|b| b.len() <= 4 * 1024 * 1024) else {
            continue;
        };
        let Some(envelope) = serde_json::from_slice::<serde_json::Value>(&bytes).ok() else {
            continue;
        };
        let Some(payload) = envelope.get("payload").and_then(|p| p.as_str()) else {
            continue;
        };
        let Some(decoded) = base64::engine::general_purpose::STANDARD
            .decode(payload)
            .ok()
        else {
            continue;
        };
        let Some(list) = serde_json::from_slice::<serde_json::Value>(&decoded).ok() else {
            continue;
        };
        if let Some(tags) = list.get("tags").and_then(|t| t.as_array()) {
            for tag in tags {
                if let (Some(id), Some(mc)) = (
                    tag.get("tag").and_then(|v| v.as_str()),
                    tag.get("minecraft").and_then(|v| v.as_str()),
                ) {
                    found.insert(id.into(), mc.into());
                }
            }
        }
    }
    found
}

pub fn catalog() -> Result<Vec<NativeVersion>, String> {
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    if let Some((at, rows)) = cache
        .lock()
        .map_err(|_| "The release cache is busy.".to_owned())?
        .as_ref()
    {
        if at.elapsed() < Duration::from_secs(60) {
            return Ok(rows.clone());
        }
    }
    static FETCH: Mutex<()> = Mutex::new(());
    let _fetch = FETCH
        .try_lock()
        .map_err(|_| "The full Rust catalog is already loading.".to_owned())?;
    let mut rows = super::client_delivery::catalog()?;
    let upstream = run(&["versions"], Duration::from_secs(8));
    let releases: Vec<Release> = match upstream {
        Ok(value) => {
            serde_json::from_value(value).map_err(|_| "Invalid Rust release catalog.".to_owned())?
        }
        Err(error) if rows.is_empty() => return Err(error),
        Err(_) => Vec::new(),
    };
    let games = minecraft_versions();
    let upstream: Vec<NativeVersion> = releases
        .into_iter()
        .map(|release| {
            let ready = runtime::load_build(&release.tag).is_ok();
            let title = games
                .get(&release.tag)
                .map(|mc| format!("Minecraft {mc} · {}", release.name))
                .unwrap_or(release.name);
            NativeVersion {
                id: release.tag,
                title,
                ready,
                installed: release.installed,
                downloadable: release.available_here,
                singleplayer_only: false,
                note: if ready {
                    "Prepared native Rust client"
                } else if release.installed {
                    "Rust client installed · matching local game files needed"
                } else if release.available_here {
                    "Published Horizon Rust build · verified download"
                } else {
                    "Archived build · Windows program no longer published"
                }
                .into(),
            }
        })
        .collect();
    for release in upstream {
        if !rows.iter().any(|native| native.id == release.id) {
            rows.push(release);
        }
    }
    *cache
        .lock()
        .map_err(|_| "The release cache is busy.".to_owned())? =
        Some((Instant::now(), rows.clone()));
    Ok(rows)
}

fn allowed_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.len() <= 100
        && tag
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"-._".contains(&c))
}

pub(super) fn install(
    tag: &str,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<String, String> {
    if !allowed_tag(tag) {
        return Err("Invalid Rust build identifier.".into());
    }
    if let Some(package) = super::client_delivery::package(tag)? {
        let _operation = OPERATIONS
            .try_lock()
            .map_err(|_| "Another native operation is in progress.".to_owned())?;
        operation.check()?;
        let result = super::client_delivery::install(&package, operation, progress)?;
        if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() {
            *cache = None;
        }
        return Ok(result);
    }
    let rows = catalog()?;
    if !rows.iter().any(|r| r.id == tag && r.downloadable) {
        return Err("This Rust build is not published for this computer.".into());
    }
    let _operation = OPERATIONS
        .try_lock()
        .map_err(|_| "Another release operation is in progress. Try again shortly.".to_owned())?;
    operation.check()?;
    progress(Update::Message(
        "Downloading and verifying the Horizon archive…",
    ));
    run_with_operation(&["install", tag], Duration::from_secs(900), Some(operation))?;
    if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *cache = None;
    }
    Ok("Native Rust client downloaded and verified. Select its matching local Minecraft folder to prepare the game files.".into())
}

pub(super) fn prepare(
    tag: &str,
    minecraft: &Path,
    server_jar: Option<&str>,
    java_home: Option<&str>,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<String, String> {
    if !allowed_tag(tag) || !minecraft.is_absolute() || !minecraft.is_dir() {
        return Err("Choose the full path of an existing Minecraft installation folder.".into());
    }
    let _operation = OPERATIONS
        .try_lock()
        .map_err(|_| "Another release operation is in progress. Try again shortly.".to_owned())?;
    operation.check()?;
    let own = super::client_delivery::package(tag)?;
    let (client, ctl, resources) = if let Some(package) = own {
        let server = server_jar
            .filter(|path| !path.trim().is_empty())
            .map(Path::new);
        let java = java_home
            .filter(|path| !path.trim().is_empty())
            .map(Path::new);
        let prepared = super::client_delivery::prepare(
            &package, minecraft, server, java, operation, progress,
        )?;
        (prepared.client, prepared.ctl, prepared.resources)
    } else {
        let folder = minecraft
            .to_str()
            .ok_or("This game folder path cannot be read.")?;
        progress(Update::Message(
            "Preparing the matching Minecraft game files…",
        ));
        run_with_operation(
            &["prepare", "--version", tag, "--minecraft", folder],
            Duration::from_secs(900),
            Some(operation),
        )?;
        let root = root()?;
        let version = root.join("horizon-dist/versions").join(tag);
        let base = version.join(".local/horizon-client");
        let resources = fs::read_dir(&base)
            .map_err(|_| "The matching game files were not prepared.".to_owned())?
            .flatten()
            .map(|e| e.path())
            .find(|p| p.join("horizon-resources.json").is_file())
            .ok_or("The prepared game manifest is missing.")?;
        // Native preparation historically treated sounds as optional. Skyline's
        // complete preparation always checks/copies the user's local sound objects.
        prepare_sounds(&version, minecraft, &resources)?;
        let client = version.join("horizon-client.exe");
        let ctl = version.join("horizon-ctl.exe");
        if !client.is_file() || !ctl.is_file() {
            return Err(
            "This Rust archive does not contain the client and control tool required by Skyline."
                .into(),
        );
        }
        (client, ctl, resources)
    };
    let root = root()?;
    operation.check()?;
    let build = serde_json::json!({"client":client,"ctl":ctl,"resources":resources,"instances":root.join("native-instances").join(tag)});
    let catalogs = [root.join("versions.json")];
    // Compatibility for an existing local developer preview, never a release dependency.
    #[cfg(debug_assertions)]
    let catalogs = {
        let mut catalogs = catalogs.to_vec();
        if let Ok(bytes) = fs::read(root.join("service.json")) {
            if let Ok(service) = serde_json::from_slice::<serde_json::Value>(&bytes) {
                if let Some(server) = service.get("server").and_then(|value| value.as_str()) {
                    if let Some(parent) = Path::new(server).parent() {
                        catalogs.push(parent.join(".local/versions.json"));
                    }
                }
            }
        }
        catalogs
    };
    for path in catalogs {
        let mut configs: serde_json::Map<String, serde_json::Value> = match fs::read(&path) {
            Ok(data) => serde_json::from_slice(&data).map_err(
                |_| "The local version catalog needs repair; existing entries were preserved.",
            )?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(error) => return Err(error.to_string()),
        };
        configs.insert(tag.to_owned(), build.clone());
        let temporary = path.with_extension("skyline-new.json");
        fs::write(
            &temporary,
            serde_json::to_vec_pretty(&configs).map_err(|e| e.to_string())?,
        )
        .map_err(|e| e.to_string())?;
        fs::rename(&temporary, &path).map_err(|e| e.to_string())?;
    }
    if let Ok(mut cache) = CACHE.get_or_init(|| Mutex::new(None)).lock() {
        *cache = None;
    }
    Ok("This native Rust build is prepared and ready in Skyline.".into())
}

pub(super) fn prepare_sounds(
    version_root: &Path,
    minecraft: &Path,
    resources: &Path,
) -> Result<(), String> {
    let tool = version_root.join("horizon-prepare.exe");
    if !tool.is_file() {
        return Err("This native archive is missing its local sound preparation tool. Restore the verified release package.".into());
    }
    let log = fs::File::create(version_root.join("skyline-sounds-prepare.log"))
        .map_err(|error| error.to_string())?;
    let errors = log.try_clone().map_err(|error| error.to_string())?;
    let mut child = Command::new(tool)
        .args(["sounds", "--minecraft-dir"])
        .arg(minecraft)
        .arg("--root")
        .arg(version_root)
        .current_dir(version_root)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(errors)
        .spawn()
        .map_err(|_| "Cannot start local sound preparation.")?;
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|error| error.to_string())? {
            return if status.success() && super::sound_assets::ready(resources) {
                Ok(())
            } else {
                Err("Matching local sound files could not be prepared. Check skyline-sounds-prepare.log in this native version's folder. No sounds are downloaded by this operation.".into())
            };
        }
        if started.elapsed() > Duration::from_secs(900) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Local sound preparation timed out. Close other applications and retry with a complete local Minecraft installation.".into());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
