//! Local server profiles keep a server nickname out of the main singleplayer folder.
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

pub fn home(base: &Path, id: &uuid::Uuid, nickname: &str) -> Result<PathBuf, String> {
    let key = hex::encode(Sha256::digest(nickname.as_bytes()));
    let target = base
        .join("server-profiles")
        .join(id.to_string())
        .join(&key[..32]);
    fs::create_dir_all(&target).map_err(|_| "Cannot create this server profile's local folder.")?;
    let target_root =
        fs::canonicalize(&target).map_err(|_| "Cannot read the server profile folder.")?;
    for name in ["options.txt", "horizon-graphics.txt"] {
        let source = base.join(name);
        let destination = target.join(name);
        if source.is_file() && !destination.exists() {
            fs::copy(source, destination)
                .map_err(|_| "Cannot inherit the installation's settings.")?;
        }
    }
    let mut managed = Vec::new();
    let mut seen = HashSet::new();
    let mut count = 0usize;
    let mut bytes = 0u64;
    for name in ["mods", "resourcepacks", "shaderpacks"] {
        if base.join(name).is_dir() {
            inherit(
                base,
                &base.join(name),
                &target,
                &target_root,
                &mut managed,
                &mut seen,
                &mut count,
                &mut bytes,
            )?;
        }
    }
    let manifest = target.join(".skyline-inherited-content.json");
    if let Ok(old) = fs::read(&manifest) {
        if let Ok(previous) = serde_json::from_slice::<Vec<PathBuf>>(&old) {
            for relative in previous {
                if !safe_relative(&relative) || managed.contains(&relative) {
                    continue;
                }
                let path = target.join(&relative);
                if let Ok(resolved) = fs::canonicalize(&path) {
                    if !resolved.starts_with(&target_root) {
                        return Err("A server-profile content path leaves its own folder.".into());
                    }
                    if path.is_file() {
                        fs::remove_file(path).map_err(
                            |_| "Close the game before updating this profile's native content.",
                        )?;
                    }
                }
            }
        }
    }
    fs::write(
        &manifest,
        serde_json::to_vec(&managed).map_err(|e| e.to_string())?,
    )
    .map_err(|_| "Cannot save the server-profile content record.")?;
    Ok(target)
}

fn safe_relative(path: &Path) -> bool {
    !path.as_os_str().is_empty()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_)))
        && path.components().next().is_some_and(|part| {
            ["mods", "resourcepacks", "shaderpacks"]
                .iter()
                .any(|name| part.as_os_str() == *name)
        })
}

#[allow(clippy::too_many_arguments)]
fn inherit(
    base: &Path,
    source: &Path,
    target: &Path,
    target_root: &Path,
    managed: &mut Vec<PathBuf>,
    seen: &mut HashSet<PathBuf>,
    count: &mut usize,
    bytes: &mut u64,
) -> Result<(), String> {
    let relative = source
        .strip_prefix(base)
        .map_err(|_| "Invalid inherited content path.")?;
    if !safe_relative(relative) {
        return Err("Invalid server-profile content path.".into());
    }
    let canonical =
        fs::canonicalize(source).map_err(|_| "Cannot read installed native content.")?;
    let meta = fs::metadata(&canonical).map_err(|_| "Cannot read installed native content.")?;
    let destination = target.join(relative);
    if meta.is_dir() {
        if !seen.insert(canonical) {
            return Err("A native-content folder contains a link cycle.".into());
        }
        fs::create_dir_all(&destination)
            .map_err(|_| "Cannot prepare server-profile native content.")?;
        if !fs::canonicalize(&destination)
            .map_err(|e| e.to_string())?
            .starts_with(target_root)
        {
            return Err("The server-profile destination leaves its own folder.".into());
        }
        for item in fs::read_dir(source).map_err(|e| e.to_string())? {
            inherit(
                base,
                &item.map_err(|e| e.to_string())?.path(),
                target,
                target_root,
                managed,
                seen,
                count,
                bytes,
            )?;
        }
    } else if meta.is_file() {
        *count += 1;
        *bytes = bytes.saturating_add(meta.len());
        if *count > 10000 || *bytes > 2 * 1024 * 1024 * 1024 {
            return Err("This installation's inherited content exceeds the server-profile limit (2 GB / 10,000 files).".into());
        }
        let parent = destination.parent().ok_or("Invalid content destination.")?;
        if !fs::canonicalize(parent)
            .map_err(|e| e.to_string())?
            .starts_with(target_root)
        {
            return Err("The server-profile destination leaves its own folder.".into());
        }
        let replace = fs::metadata(&destination).map_or(true, |old| {
            old.len() != meta.len() || old.modified().ok() != meta.modified().ok()
        });
        if replace {
            if destination.exists() {
                if !fs::canonicalize(&destination)
                    .map_err(|e| e.to_string())?
                    .starts_with(target_root)
                {
                    return Err("The server-profile content leaves its own folder.".into());
                }
                fs::remove_file(&destination)
                    .map_err(|_| "Close the game before changing its native content.")?;
            }
            if fs::hard_link(&canonical, &destination).is_err() {
                fs::copy(&canonical, &destination)
                    .map_err(|_| "Cannot inherit the selected native content.")?;
            }
        }
        managed.push(relative.to_path_buf());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::home;
    use std::fs;
    #[test]
    fn server_profiles_inherit_content_without_copying_singleplayer_worlds() {
        let scratch = tempfile::tempdir().unwrap();
        let base = scratch.path();
        fs::create_dir_all(base.join("mods")).unwrap();
        fs::write(base.join("mods/test.hmod"), b"original local test fixture").unwrap();
        fs::create_dir_all(base.join("saves/ExistingWorld")).unwrap();
        fs::write(
            base.join("saves/ExistingWorld/level.dat"),
            b"must remain in the main folder",
        )
        .unwrap();
        let id = uuid::Uuid::new_v4();
        let profile = home(base, &id, "Dynamic_SKY").unwrap();
        assert!(profile.starts_with(base));
        assert!(profile.join("mods/test.hmod").is_file());
        assert!(!profile.join("saves").exists());
        assert_eq!(
            fs::read(base.join("saves/ExistingWorld/level.dat")).unwrap(),
            b"must remain in the main folder"
        );
        let second = home(base, &id, "DifferentName").unwrap();
        assert_ne!(profile, second);
        fs::remove_file(base.join("mods/test.hmod")).unwrap();
        home(base, &id, "Dynamic_SKY").unwrap();
        assert!(!profile.join("mods/test.hmod").exists());
    }
}
