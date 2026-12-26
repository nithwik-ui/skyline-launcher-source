//! Local-only world detection and copy imports. No saves are read by the account server.
use super::runtime;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Serialize)]
pub struct World {
    id: String,
    name: String,
    source: String,
    version: Option<String>,
    #[serde(skip)]
    path: PathBuf,
}
fn linked(path: &Path) -> bool {
    fs::symlink_metadata(path).map_or(true, |m| m.file_attributes() & 0x400 != 0)
}
fn account_name(username: &str) -> bool {
    if uuid::Uuid::parse_str(username).is_ok() {
        return true;
    }
    (3..=16).contains(&username.len())
        && username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

pub fn list(username: &str) -> Result<Vec<World>, String> {
    if !account_name(username) {
        return Err("Sign in with a valid Skyline account.".into());
    }
    let mut roots = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push((
            PathBuf::from(appdata).join(".minecraft/saves"),
            "Minecraft".to_owned(),
            None,
        ));
    }
    for version in runtime::installed_versions() {
        let home = runtime::instance_folder(username, &version)?;
        roots.push((
            home.join("saves"),
            format!("Skyline {version}"),
            Some(version.clone()),
        ));
        if let Ok(servers) = fs::read_dir(home.join("server-profiles")) {
            for server in servers.flatten().filter(|item| !linked(&item.path())) {
                if let Ok(profiles) = fs::read_dir(server.path()) {
                    for profile in profiles.flatten().filter(|item| !linked(&item.path())) {
                        roots.push((
                            profile.path().join("saves"),
                            format!("Skyline {version} server profile"),
                            Some(version.clone()),
                        ));
                    }
                }
            }
        }
        if let Ok(items) = fs::read_dir(home.join("installations")) {
            for item in items.flatten() {
                if !linked(&item.path()) {
                    roots.push((
                        item.path().join("saves"),
                        format!("Skyline {version}"),
                        Some(version.clone()),
                    ));
                }
            }
        }
    }
    let root = super::storage::root()?;
    {
        let metadata = root.join("horizon-dist/instances.json");
        if let Some(store) = fs::read(metadata)
            .ok()
            .filter(|b| b.len() < 1024 * 1024)
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        {
            if let Some(instances) = store.get("instances").and_then(|v| v.as_object()) {
                let prefix = format!("Skyline-{username}-");
                for (id, instance) in instances {
                    let Some(name) = instance.get("name").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    if !name.starts_with(&prefix)
                        || uuid::Uuid::parse_str(&name[prefix.len()..]).is_err()
                        || !id
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                    {
                        continue;
                    }
                    roots.push((
                        root.join("horizon-dist/game/instances")
                            .join(id)
                            .join("saves"),
                        "Skyline installation".into(),
                        None,
                    ));
                }
            }
        }
    }
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for (root, source, version) in roots {
        if linked(&root) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&root) else {
            continue;
        };
        for entry in entries.flatten().take(500) {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || linked(&path)
                || !path.is_dir()
                || !path.join("level.dat").is_file()
                || linked(&path.join("level.dat"))
            {
                continue;
            }
            let path = fs::canonicalize(path).map_err(|e| e.to_string())?;
            let key = path.to_string_lossy().to_lowercase();
            if !seen.insert(key.clone()) {
                continue;
            }
            let id = hex::encode(Sha256::digest(key.as_bytes()))[..24].to_owned();
            result.push(World {
                id,
                name,
                source: source.clone(),
                version: version.clone(),
                path,
            });
        }
    }
    Ok(result)
}

fn inspect(path: &Path, files: &mut u64, bytes: &mut u64) -> Result<(), String> {
    let metadata = fs::symlink_metadata(path).map_err(|e| e.to_string())?;
    if metadata.file_attributes() & 0x400 != 0 {
        return Err("Worlds containing links or reparse points cannot be imported.".into());
    }
    *files += 1;
    if metadata.is_file() {
        *bytes += metadata.len();
    }
    if *files > 25000 || *bytes > 4 * 1024 * 1024 * 1024 {
        return Err("This world exceeds the 4 GB / 25,000 file import limit.".into());
    }
    if metadata.is_dir() {
        for entry in fs::read_dir(path).map_err(|e| e.to_string())? {
            inspect(&entry.map_err(|e| e.to_string())?.path(), files, bytes)?;
        }
    } else if !metadata.is_file() {
        return Err("Unsupported world file type.".into());
    }
    Ok(())
}
fn copy(source: &Path, target: &Path) -> Result<(), String> {
    if linked(source) {
        return Err("A world path changed to a link while importing.".into());
    }
    let metadata = fs::symlink_metadata(source).map_err(|e| e.to_string())?;
    if metadata.is_dir() {
        fs::create_dir(target).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            if entry.file_name() == "session.lock" {
                continue;
            }
            copy(&entry.path(), &target.join(entry.file_name()))?;
        }
    } else {
        fs::copy(source, target).map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub fn import(
    username: &str,
    id: &str,
    target_home: &Path,
    acknowledge: bool,
) -> Result<serde_json::Value, String> {
    if !acknowledge {
        return Err("Confirm version compatibility before importing a copy.".into());
    }
    let source = list(username)?
        .into_iter()
        .find(|w| w.id == id)
        .ok_or("That local world was not found. Refresh the list.")?;
    let lock_path = source.path.join("session.lock");
    let _source_lock = if lock_path.is_file() {
        let lock = fs::File::open(lock_path).map_err(|e| e.to_string())?;
        lock.try_lock_shared()
            .map_err(|_| "Close this world in the game before importing a consistent copy.")?;
        Some(lock)
    } else {
        None
    };
    inspect(&source.path, &mut 0, &mut 0)?;
    let saves = target_home.join("saves");
    fs::create_dir_all(&saves).map_err(|e| e.to_string())?;
    if linked(target_home) || linked(&saves) {
        return Err("The destination world folder cannot be a link.".into());
    }
    let uuid = uuid::Uuid::new_v4().simple().to_string();
    let name = format!(
        "{}-copy-{}",
        source
            .name
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || " _-".contains(c) {
                c
            } else {
                '_'
            })
            .take(45)
            .collect::<String>(),
        &uuid[..8]
    );
    let staging_root = target_home.join(".skyline-imports");
    if staging_root.exists() && linked(&staging_root) {
        return Err("The import staging folder cannot be a link.".into());
    }
    fs::create_dir_all(&staging_root).map_err(|e| e.to_string())?;
    let staging = staging_root.join(uuid);
    copy(&source.path, &staging)?;
    fs::rename(&staging, saves.join(&name)).map_err(|e| e.to_string())?;
    Ok(serde_json::json!({"ok":true,"name":name,"originalPreserved":true}))
}

fn merge(source: &Path, target: &Path, backup: &Path) -> Result<(), String> {
    if linked(source) || (target.exists() && linked(target)) {
        return Err("Linked modpack paths are not supported.".into());
    }
    if source.is_dir() {
        fs::create_dir_all(target).map_err(|e| e.to_string())?;
        for entry in fs::read_dir(source).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            merge(
                &entry.path(),
                &target.join(entry.file_name()),
                &backup.join(entry.file_name()),
            )?;
        }
    } else {
        if target.is_file() && !backup.exists() {
            if let Some(parent) = backup.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            fs::copy(target, backup).map_err(|e| e.to_string())?;
        }
        fs::copy(source, target).map_err(|e| e.to_string())?;
    }
    Ok(())
}
pub(super) fn link_pack(source: &Path, target: &Path) -> Result<(), String> {
    let folders = [
        "horizon-mods",
        "resourcepacks",
        "shaderpacks",
        "config",
        "defaultconfigs",
        "options.txt",
        "horizon-mods.txt",
        "servers.dat",
        "horizon-settings.json",
    ];
    let mut files = 0;
    let mut bytes = 0;
    for name in folders {
        let path = source.join(name);
        if path.exists() {
            inspect(&path, &mut files, &mut bytes)?;
        }
    }
    for name in folders {
        let path = source.join(name);
        if path.exists() {
            merge(
                &path,
                &target.join(name),
                &target.join(".skyline-before-modpack").join(name),
            )?;
        }
    }
    Ok(())
}
