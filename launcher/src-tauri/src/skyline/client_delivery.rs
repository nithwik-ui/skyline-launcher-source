//! Skyline's pinned native binaries, independent of upstream archive retention.
use super::{
    NativeVersion, account_transport,
    client_package::{self, ClientPackage},
    operation::{Operation, Update, stop_child},
    runtime, storage,
};
use serde::Deserialize;
use sha1::Digest;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[derive(Deserialize)]
struct Catalog {
    #[serde(rename = "schemaVersion")]
    schema_version: u32,
    items: Vec<ClientPackage>,
}
pub fn packages() -> Result<Vec<ClientPackage>, String> {
    let catalog: Catalog = serde_json::from_str(include_str!(
        "../../../../website/site/data/skyline-clients.json"
    ))
    .map_err(|_| "The Skyline native package catalog is invalid.")?;
    if catalog.schema_version != 1 {
        return Err("Unsupported native package catalog.".into());
    }
    for package in &catalog.items {
        package.validate()?;
    }
    Ok(catalog.items)
}
pub fn package(id: &str) -> Result<Option<ClientPackage>, String> {
    Ok(packages()?.into_iter().find(|package| package.id == id))
}
fn library() -> Result<PathBuf, String> {
    Ok(storage::root()?.join("skyline-native/versions"))
}

fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    crate::auth::http::builder(env!("CARGO_PKG_VERSION"))
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(10))
        .timeout(timeout)
        .user_agent(concat!("SkylineLauncher/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|_| "The secure native download connection could not be created.".into())
}

pub fn catalog() -> Result<Vec<NativeVersion>, String> {
    let packages = packages()?;
    let library = library()?;
    Ok(packages
        .into_iter()
        .map(|package| {
            let folder = client_package::installed_folder(&library, &package);
            let ready = folder.as_ref().is_some_and(|folder| {
                runtime::load_build(&package.id).is_ok_and(|build| {
                    fs::canonicalize(build.client)
                        .ok()
                        .zip(fs::canonicalize(folder.join("Skyline-Client.exe")).ok())
                        .is_some_and(|(actual, expected)| actual == expected)
                })
            });
            // The bundled catalog pins both the URL and the archive hash. The
            // download itself can report an unavailable server without hiding versions.
            let downloadable = account_transport::origin().ok().flatten().is_some();
            NativeVersion {
                id: package.id,
                title: format!("Minecraft {} · Skyline native Rust", package.minecraft),
                ready,
                installed: folder.is_some(),
                downloadable,
                singleplayer_only: false,
                note: if ready {
                    "Prepared Skyline native client"
                } else if folder.is_some() {
                    "Skyline client installed · prepare your matching local game files"
                } else if downloadable {
                    "Skyline-hosted native software · pinned integrity verification"
                } else {
                    "Skyline native package · download publication pending"
                }
                .into(),
            }
        })
        .collect())
}

struct Download(PathBuf);
impl Drop for Download {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
fn download(
    url: reqwest::Url,
    destination: &Path,
    expected: Option<u64>,
    maximum: u64,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<(), String> {
    let client = client(Duration::from_secs(900))?;
    let mut file = File::create_new(destination).map_err(|e| e.to_string())?;
    tauri::async_runtime::block_on(async {
        tokio::select! {
          error = operation.cancelled() => Err(error),
          result = async {
          let mut response = client
              .get(url)
              .header(reqwest::header::ACCEPT_ENCODING, "identity")
              .send()
              .await
              .map_err(|_| "The native download could not be reached securely.")?;
          if response.status() != reqwest::StatusCode::OK {
              return Err(
                  "This download is not available yet. Please refresh and retry later.".into(),
              );
          }
          if response
              .content_length()
              .is_some_and(|length| length > maximum || expected.is_some_and(|bytes| length != bytes))
          {
              return Err("The download has an unexpected size.".into());
          }
          let total = expected.or(response.content_length()).filter(|total| *total > 0);
          let started = Instant::now();
          let mut last_update = started;
          if let Some(total) = total {
              progress(Update::Download { bytes: 0, total, elapsed: Duration::ZERO });
          }
          let mut bytes = 0u64;
          while let Some(chunk) = response
              .chunk()
              .await
              .map_err(|_| "The native download was interrupted. Please retry.")?
          {
              bytes += chunk.len() as u64;
              if bytes > maximum || expected.is_some_and(|expected| bytes > expected) {
                  return Err("The download exceeded its size limit.".into());
              }
              operation.check()?;
              file.write_all(&chunk).map_err(|e| e.to_string())?;
              if let Some(total) = total {
                  if bytes <= total && (bytes == total || last_update.elapsed() >= Duration::from_millis(200)) {
                      progress(Update::Download { bytes, total, elapsed: started.elapsed() });
                      last_update = Instant::now();
                  }
              }
          }
          if expected.is_some_and(|expected| bytes != expected) {
              return Err("The native download was incomplete. Please retry.".into());
          }
          file.sync_all().map_err(|e| e.to_string())?;
          Ok(())
          } => result,
        }
    })
}

pub(super) fn install(
    package: &ClientPackage,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<String, String> {
    if super::activity::busy() {
        return Err(
            "Close the running game before installing or repairing native software.".into(),
        );
    }
    package.validate()?;
    let base = account_transport::origin()?
        .ok_or("Skyline's native download service is not configured.")?;
    let folder = storage::root()?.join("skyline-native/downloads");
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let archive = Download(folder.join(format!("{}.zip", uuid::Uuid::new_v4())));
    download(
        base.join(&package.download_path())
            .map_err(|_| "Invalid pinned native download path.")?,
        &archive.0,
        Some(package.bytes),
        package.bytes,
        operation,
        progress,
    )?;
    progress(Update::Message("Verifying and unpacking the Rust client…"));
    client_package::install_archive(&archive.0, &library()?, package, || operation.check())?;
    Ok("Skyline native client downloaded and verified. Prepare its matching local game files next.".into())
}

fn sha1_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hash = sha1::Sha1::new();
    let mut buffer = [0u8; 65536];
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
    }
    Ok(hex::encode(hash.finalize()))
}

fn server_file(
    work: &Path,
    lock: &serde_json::Value,
    supplied: Option<&Path>,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<PathBuf, String> {
    let expected = lock
        .get("minecraft")
        .and_then(|value| value.get("server_sha1"))
        .and_then(|value| value.as_str())
        .filter(|value| value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("The native game lock has no matching server-file pin.")?;
    if let Some(path) = supplied {
        if !path.is_absolute() || !path.is_file() || sha1_file(path)? != expected {
            return Err("Choose the matching official server JAR for this game version.".into());
        }
        return Ok(path.to_path_buf());
    }
    let destination = work.join("skyline-server.jar");
    if destination.is_file() && sha1_file(&destination)? == expected {
        return Ok(destination);
    }
    let partial = Download(work.join(format!("server-{}.jar", uuid::Uuid::new_v4())));
    // The content-addressed official server program is used as exporter input.
    // Assets and all sound files are still copied only from the user's local library.
    let url = reqwest::Url::parse(&format!(
        "https://piston-data.mojang.com/v1/objects/{expected}/server.jar"
    ))
    .map_err(|_| "Invalid official server-file URL.")?;
    progress(Update::Message(
        "Downloading the matching official preparation file…",
    ));
    download(
        url,
        &partial.0,
        None,
        256 * 1024 * 1024,
        operation,
        progress,
    )?;
    if sha1_file(&partial.0)? != expected {
        return Err("The official preparation file failed its pinned integrity check.".into());
    }
    fs::rename(&partial.0, &destination).map_err(|e| e.to_string())?;
    Ok(destination)
}

pub struct PreparedClient {
    pub client: PathBuf,
    pub ctl: PathBuf,
    pub resources: PathBuf,
}
pub(super) fn prepare(
    package: &ClientPackage,
    minecraft: &Path,
    server: Option<&Path>,
    java: Option<&Path>,
    operation: &Operation,
    progress: &impl Fn(Update<'_>),
) -> Result<PreparedClient, String> {
    if super::activity::busy() {
        return Err("Close the game before preparing its native resource files.".into());
    }
    let folder = client_package::installed_folder(&library()?, package)
        .ok_or("Download this Skyline native client first.")?;
    progress(Update::Message("Checking the installed Rust client…"));
    client_package::verify_installed(&folder, package)?;
    operation.check()?;
    let work = storage::root()?
        .join("skyline-native/preparation")
        .join(format!("{}-{}", package.id, &package.sha256[..12]));
    fs::create_dir_all(&work).map_err(|e| e.to_string())?;
    for file in &package.files {
        operation.check()?;
        if file.path == "Skyline-Client.exe"
            || file.path == "horizon-ctl.exe"
            || file.path.ends_with(".dll")
        {
            continue;
        }
        let destination = work.join(&file.path);
        fs::create_dir_all(
            destination
                .parent()
                .ok_or("Invalid native preparation path.")?,
        )
        .map_err(|e| e.to_string())?;
        fs::copy(folder.join(&file.path), destination).map_err(|e| e.to_string())?;
    }
    let lock: serde_json::Value = serde_json::from_slice(
        &fs::read(work.join("research-lock.json")).map_err(|e| e.to_string())?,
    )
    .map_err(|_| "Invalid native preparation lock.")?;
    let server = server_file(&work, &lock, server, operation, progress)?;
    let log_path = work.join("skyline-prepare.log");
    let log = File::create(&log_path).map_err(|e| e.to_string())?;
    let mut command = Command::new(work.join("horizon-prepare.exe"));
    command
        .arg("--prepare")
        .arg("--minecraft-dir")
        .arg(minecraft)
        .arg("--server-jar")
        .arg(server)
        .arg("--root")
        .arg(&work)
        .current_dir(&work)
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(|e| e.to_string())?)
        .stderr(log);
    if let Some(java) = java {
        if !java.is_absolute() || !java.join("bin/java.exe").is_file() {
            return Err(
                "Choose a Java runtime folder containing bin/java.exe for preparation.".into(),
            );
        }
        command.env("JAVA_HOME", java);
    }
    operation.check()?;
    progress(Update::Message("Checking your matching Minecraft files…"));
    let mut child = command
        .spawn()
        .map_err(|_| "The verified native preparation tool could not start.")?;
    let started = Instant::now();
    let mut previous = String::new();
    let mut last_checked = started;
    loop {
        operation.check_child(&mut child)?;
        if last_checked.elapsed() >= Duration::from_secs(1) {
            if let Ok(output) = fs::read_to_string(&log_path) {
                if let Some(line) = output.lines().rev().find(|line| {
                    [
                        "Copying",
                        "Writing",
                        "Exporting",
                        "Running",
                        "Checked",
                        "Wrote",
                        "Preparing",
                    ]
                    .iter()
                    .any(|prefix| line.starts_with(*prefix))
                        || line.starts_with("Using imported")
                }) {
                    if line != previous {
                        previous = line.to_string();
                        progress(Update::Message(&previous));
                    }
                }
            }
            last_checked = Instant::now();
        }
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(format!(
                    "Matching local game files could not be prepared. Check {}. Your original game folders were preserved.",
                    work.join("skyline-prepare.log").display()
                ));
            }
            break;
        }
        if started.elapsed() > Duration::from_secs(900) {
            stop_child(&mut child);
            return Err("Native preparation timed out. Close other applications and retry.".into());
        }
        std::thread::sleep(Duration::from_millis(150));
    }
    let resources = work.join(".local/horizon-client").join(&package.minecraft);
    operation.check()?;
    progress(Update::Message("Preparing game sounds…"));
    super::releases::prepare_sounds(&work, minecraft, &resources)?;
    if !resources.join("horizon-resources.json").is_file() {
        return Err("The native preparer did not produce its game manifest.".into());
    }
    Ok(PreparedClient {
        client: folder.join("Skyline-Client.exe"),
        ctl: folder.join("horizon-ctl.exe"),
        resources,
    })
}
