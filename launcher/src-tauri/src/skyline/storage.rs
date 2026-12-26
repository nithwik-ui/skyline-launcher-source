//! Writable state is separate from the installed program and bundled tools.
use std::path::{Path, PathBuf};
#[cfg(not(debug_assertions))]
use std::sync::OnceLock;

pub const DATA_DIR: &str = "skyline-rust";

#[cfg(not(debug_assertions))]
static ACTIVE_ROOT: OnceLock<PathBuf> = OnceLock::new();

pub fn use_data_folder(data_folder: &Path) {
    #[cfg(not(debug_assertions))]
    {
        let destination = data_folder.join(DATA_DIR);
        let previous = std::env::var_os("LOCALAPPDATA")
            .map(|path| PathBuf::from(path).join("SkylineLauncher"));
        let path = if destination.is_dir() {
            destination
        } else {
            previous.filter(|path| path.is_dir()).unwrap_or(destination)
        };
        let _ = ACTIVE_ROOT.set(path);
    }
    #[cfg(debug_assertions)]
    let _ = data_folder;
}

pub fn package_root() -> Result<PathBuf, String> {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .ok_or_else(|| "Cannot locate Skyline's installed program.".into())
}

pub fn root() -> Result<PathBuf, String> {
    #[cfg(debug_assertions)]
    let root = package_root()?;
    #[cfg(not(debug_assertions))]
    let root = active_root()?.to_path_buf();
    std::fs::create_dir_all(&root).map_err(|_| "Cannot open Skyline's local data folder.")?;
    Ok(root)
}

#[cfg(not(debug_assertions))]
fn active_root() -> Result<&'static Path, String> {
    ACTIVE_ROOT
        .get()
        .map(PathBuf::as_path)
        .ok_or_else(|| "Skyline's local data folder is unavailable.".into())
}

pub fn extra_move_bytes(data_folder: &Path) -> u64 {
    #[cfg(not(debug_assertions))]
    if let Ok(active) = active_root()
        && active != data_folder.join(DATA_DIR)
    {
        return crate::data_place::tree_size(active);
    }
    let _ = data_folder;
    0
}

pub fn finish_copy(from: &Path, to: &Path) -> crate::error::LauncherResult<()> {
    #[cfg(not(debug_assertions))]
    {
        let Ok(active) = active_root() else {
            return Ok(());
        };
        let target = to.join(DATA_DIR);
        if active != from.join(DATA_DIR) && active.is_dir() {
            let (_, target_state) = crate::location::check_target(active, &target)?;
            if target_state != crate::location::TargetState::Empty {
                return Err(crate::error::LauncherError::invalid_input(
                    "The destination already has Rust game data.",
                ));
            }
            crate::location::copy_tree(active, &target, &|_, _| {})?;
        }
        update_catalog_paths(active, &target)?;
    }
    let _ = (from, to);
    Ok(())
}

#[cfg(any(not(debug_assertions), test))]
fn update_catalog_paths(from: &Path, to: &Path) -> crate::error::LauncherResult<()> {
    use crate::error::LauncherError;
    use std::{fs, io};
    for (name, keys) in [
        (
            "versions.json",
            &["client", "ctl", "resources", "instances"][..],
        ),
        (
            "horizon-dist/skyline-native-programs.json",
            &["program"][..],
        ),
    ] {
        let path = to.join(name);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(LauncherError::from_io(
                    &error,
                    "Reading the copied Rust library",
                ));
            }
        };
        let mut records: serde_json::Map<String, serde_json::Value> =
            serde_json::from_slice(&bytes).map_err(|_| {
                LauncherError::invalid_input("Fix the local Rust catalog before moving its data.")
            })?;
        for record in records
            .values_mut()
            .filter_map(serde_json::Value::as_object_mut)
        {
            for key in keys {
                if let Some(value) = record.get_mut(*key)
                    && let Some(relative) = value
                        .as_str()
                        .and_then(|path| Path::new(path).strip_prefix(from).ok())
                {
                    *value = serde_json::to_value(to.join(relative)).map_err(|_| {
                        LauncherError::invalid_input("The new Rust library path is unavailable.")
                    })?;
                }
            }
        }
        let bytes = serde_json::to_vec_pretty(&records)
            .map_err(|_| LauncherError::internal("Couldn’t save the copied Rust library."))?;
        crate::storage::atomic::write(&path, &bytes)
            .map_err(|error| LauncherError::from_io(&error, "Saving the copied Rust library"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebases_managed_game_paths_in_the_copy_only() {
        let workspace = tempfile::tempdir().unwrap();
        let original = workspace.path().join("old");
        let copy = workspace.path().join("new");
        let external = workspace
            .path()
            .join("separate-library")
            .join("control.exe");
        let relative_client = Path::new("skyline-native/versions/26.4/client.exe");
        let build = serde_json::json!({"26.4": {
            "client": original.join(relative_client),
            "ctl": external,
            "instances": original.join("native-instances/26.4")
        }});
        for root in [&original, &copy] {
            std::fs::create_dir_all(root).unwrap();
            std::fs::write(root.join("versions.json"), build.to_string()).unwrap();
        }

        update_catalog_paths(&original, &copy).unwrap();
        let read = |root: &Path| -> serde_json::Value {
            serde_json::from_slice(&std::fs::read(root.join("versions.json")).unwrap()).unwrap()
        };
        assert_eq!(read(&original), build);
        let updated = read(&copy);
        assert_eq!(
            updated["26.4"]["client"],
            serde_json::json!(copy.join(relative_client))
        );
        assert_eq!(updated["26.4"]["ctl"], serde_json::json!(external));
        assert_eq!(
            updated["26.4"]["instances"],
            serde_json::json!(copy.join("native-instances/26.4"))
        );
    }
}
