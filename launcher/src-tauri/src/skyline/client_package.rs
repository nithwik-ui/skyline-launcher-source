//! Pinned software packages. Minecraft jars, assets, sounds and worlds stay separate.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const MAX_ARCHIVE: u64 = 350 * 1024 * 1024;
const MAX_EXPANDED: u64 = 600 * 1024 * 1024;
const MAX_FILES: usize = 2048;
const MARKER: &str = "skyline-package.json";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackageFile {
    pub path: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceArchive {
    pub file_name: String,
    pub bytes: u64,
    pub sha256: String,
}
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientPackage {
    pub id: String,
    pub minecraft: String,
    pub title: String,
    pub file_name: String,
    pub sha256: String,
    pub bytes: u64,
    pub files: Vec<PackageFile>,
    pub source: Option<SourceArchive>,
    pub upstream_commit: String,
    pub includes_game_assets: bool,
}

fn hash_valid(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
pub fn safe_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 220
        && value.split('/').all(|part| {
            let stem = part
                .split('.')
                .next()
                .unwrap_or_default()
                .to_ascii_uppercase();
            !part.is_empty()
                && part != "."
                && part != ".."
                && !part.ends_with(['.', ' '])
                && part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_$.-".contains(&b))
                && !["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$", "CLOCK$"]
                    .contains(&stem.as_str())
                && !(stem.len() == 4
                    && (stem.starts_with("COM") || stem.starts_with("LPT"))
                    && matches!(stem.as_bytes()[3], b'1'..=b'9'))
        })
}
impl ClientPackage {
    pub fn validate(&self) -> Result<(), String> {
        if !["26.3", "26.4"].contains(&self.id.as_str())
            || self.minecraft != self.id
            || !hash_valid(&self.sha256)
            || self.bytes == 0
            || self.bytes > MAX_ARCHIVE
            || self.includes_game_assets
            || self.file_name
                != format!(
                    "Skyline-Client-{}-{}-windows-x86_64.zip",
                    self.id,
                    &self.sha256[..12]
                )
            || self.upstream_commit.len() != 40
            || !self.upstream_commit.bytes().all(|b| b.is_ascii_hexdigit())
            || self.files.len() > MAX_FILES
        {
            return Err("The pinned Skyline client package is invalid.".into());
        }
        if self.id == "26.4" && self.source.is_none() {
            return Err("This native client is missing its corresponding-source record.".into());
        }
        if let Some(source) = &self.source {
            if !safe_name(&source.file_name)
                || source.file_name.contains('/')
                || !source.file_name.ends_with(".zip")
                || !hash_valid(&source.sha256)
                || source.bytes < 1024
            {
                return Err("The native source record is invalid.".into());
            }
        }
        let mut names = BTreeSet::new();
        let mut total = 0u64;
        for file in &self.files {
            if !safe_name(&file.path)
                || file.path == MARKER
                || !hash_valid(&file.sha256)
                || !names.insert(file.path.to_ascii_lowercase())
            {
                return Err("The native software file list is invalid.".into());
            }
            total = total
                .checked_add(file.bytes)
                .ok_or("Native package size overflow.")?;
            if total > MAX_EXPANDED {
                return Err("The native software expands beyond its size limit.".into());
            }
        }
        if [
            "Skyline-Client.exe",
            "horizon-ctl.exe",
            "horizon-prepare.exe",
            "research-lock.json",
            "exporters/manifest.json",
            "LICENSE",
        ]
        .iter()
        .any(|name| !self.files.iter().any(|file| file.path == *name))
        {
            return Err("The native software package is incomplete.".into());
        }
        Ok(())
    }
    pub fn download_path(&self) -> String {
        format!("/native/files/{}/{}", self.id, self.file_name)
    }
    pub fn directory_name(&self) -> String {
        format!("{}-{}", self.id, &self.sha256[..12])
    }
}

pub fn file_hash(path: &Path) -> Result<(String, u64), String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut buffer = [0u8; 65536];
    let mut digest = Sha256::new();
    let mut bytes = 0;
    loop {
        let count = file.read(&mut buffer).map_err(|e| e.to_string())?;
        if count == 0 {
            break;
        }
        bytes += count as u64;
        digest.update(&buffer[..count]);
    }
    Ok((hex::encode(digest.finalize()), bytes))
}

fn plain(metadata: &fs::Metadata) -> bool {
    if metadata.file_type().is_symlink() {
        return false;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    true
}

pub fn installed_folder(root: &Path, package: &ClientPackage) -> Option<PathBuf> {
    package.validate().ok()?;
    let folder = root.join(package.directory_name());
    let metadata = fs::symlink_metadata(&folder).ok()?;
    if !metadata.is_dir() || !plain(&metadata) {
        return None;
    }
    let marker = folder.join(MARKER);
    if fs::metadata(&marker).ok()?.len() > 1024 {
        return None;
    }
    let marker: serde_json::Value = serde_json::from_slice(&fs::read(marker).ok()?).ok()?;
    if marker.get("sha256").and_then(|v| v.as_str()) != Some(package.sha256.as_str()) {
        return None;
    }
    [
        "Skyline-Client.exe",
        "horizon-ctl.exe",
        "horizon-prepare.exe",
    ]
    .iter()
    .all(|name| folder.join(name).is_file())
    .then_some(folder)
}

pub fn verify_installed(folder: &Path, package: &ClientPackage) -> Result<(), String> {
    package.validate()?;
    let canonical = fs::canonicalize(folder).map_err(|e| e.to_string())?;
    for expected in &package.files {
        let path = folder.join(&expected.path);
        let metadata = fs::symlink_metadata(&path)
            .map_err(|_| "Native software files are missing. Repair this client.")?;
        if !metadata.is_file()
            || !plain(&metadata)
            || metadata.len() != expected.bytes
            || !fs::canonicalize(&path)
                .map_err(|e| e.to_string())?
                .starts_with(&canonical)
        {
            return Err(
                "A native software file is invalid. Repair this client before preparing it.".into(),
            );
        }
        if file_hash(&path)? != (expected.sha256.clone(), expected.bytes) {
            return Err(
                "A native software file failed its integrity check. Repair this client.".into(),
            );
        }
    }
    Ok(())
}

struct Stage {
    root: PathBuf,
    path: PathBuf,
}
impl Drop for Stage {
    fn drop(&mut self) {
        // Only remove the fresh UUID staging directory we created, after resolving
        // it beneath the explicit native library. Never recursively clean clients.
        if let (Ok(metadata), Ok(path)) = (
            fs::symlink_metadata(&self.path),
            fs::canonicalize(&self.path),
        ) {
            if metadata.is_dir()
                && plain(&metadata)
                && path.starts_with(&self.root)
                && path != self.root
            {
                let _ = fs::remove_dir_all(&self.path);
            }
        }
    }
}

pub fn install_archive(
    archive: &Path,
    root: &Path,
    package: &ClientPackage,
    check: impl Fn() -> Result<(), String>,
) -> Result<PathBuf, String> {
    package.validate()?;
    if file_hash(archive)? != (package.sha256.clone(), package.bytes) {
        return Err("The Skyline native download failed its pinned integrity check.".into());
    }
    fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let root = fs::canonicalize(root).map_err(|e| e.to_string())?;
    let target = root.join(package.directory_name());
    if let Some(installed) = installed_folder(&root, package) {
        if verify_installed(&installed, package).is_ok() {
            return Ok(installed);
        }
    }
    let stage = Stage {
        path: root.join(format!(".staging-{}", uuid::Uuid::new_v4())),
        root: root.clone(),
    };
    fs::create_dir(&stage.path).map_err(|e| e.to_string())?;
    let expected: BTreeMap<_, _> = package
        .files
        .iter()
        .map(|file| (file.path.as_str(), file))
        .collect();
    let mut reader = zip::ZipArchive::new(File::open(archive).map_err(|e| e.to_string())?)
        .map_err(|_| "The native download is not a valid software archive.")?;
    if reader.len() != expected.len() {
        return Err("The native archive file list does not match its release.".into());
    }
    let mut seen = BTreeSet::new();
    for index in 0..reader.len() {
        check()?;
        let mut entry = reader
            .by_index(index)
            .map_err(|_| "The native software archive cannot be read.")?;
        let name = entry
            .name()
            .map_err(|_| "The native archive contains an invalid file name.")?
            .into_owned();
        let mode = entry.unix_mode().unwrap_or(0) & 0o170000;
        if entry.is_dir()
            || !safe_name(&name)
            || !seen.insert(name.clone())
            || ![0, 0o100000].contains(&mode)
        {
            return Err("The native archive contains an unsafe or duplicate entry.".into());
        }
        let file = expected
            .get(name.as_str())
            .ok_or("The native archive contains an unexpected file.")?;
        if entry.size() != file.bytes {
            return Err("A native software file has the wrong size.".into());
        }
        let path = stage.path.join(&name);
        fs::create_dir_all(path.parent().ok_or("Invalid native software path.")?)
            .map_err(|e| e.to_string())?;
        let mut output = File::create_new(&path).map_err(|e| e.to_string())?;
        let mut digest = Sha256::new();
        let mut bytes = 0u64;
        let mut buffer = [0u8; 65536];
        loop {
            check()?;
            let count = entry
                .read(&mut buffer)
                .map_err(|_| "A native software file could not be extracted.")?;
            if count == 0 {
                break;
            }
            bytes += count as u64;
            if bytes > file.bytes {
                return Err("A native software file exceeded its declared size.".into());
            }
            digest.update(&buffer[..count]);
            output
                .write_all(&buffer[..count])
                .map_err(|e| e.to_string())?;
        }
        if bytes != file.bytes || hex::encode(digest.finalize()) != file.sha256 {
            return Err("An extracted native software file failed verification.".into());
        }
        output.sync_all().map_err(|e| e.to_string())?;
    }
    fs::write(
        stage.path.join(MARKER),
        serde_json::to_vec(&serde_json::json!({"schemaVersion":1,"sha256":package.sha256}))
            .map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;
    check()?;
    let backup = if target.exists() {
        let metadata = fs::symlink_metadata(&target).map_err(|e| e.to_string())?;
        if !metadata.is_dir()
            || !plain(&metadata)
            || !fs::canonicalize(&target)
                .map_err(|e| e.to_string())?
                .starts_with(&root)
        {
            return Err("The existing native library path is unsafe.".into());
        }
        let backup = root.join(format!("retained-{}-{}", package.id, uuid::Uuid::new_v4()));
        // Both resolved source and destination parent stay in this explicit library.
        fs::rename(&target, &backup)
            .map_err(|_| "Close the running game before repairing this native client.")?;
        Some(backup)
    } else {
        None
    };
    if let Err(error) = fs::rename(&stage.path, &target) {
        if let Some(backup) = backup {
            let _ = fs::rename(backup, &target);
        }
        return Err(format!(
            "The verified native package could not be installed. Previous files were retained: {error}"
        ));
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample_archive(
        parent: &Path,
        entries: Option<Vec<(&str, Vec<u8>)>>,
    ) -> (PathBuf, ClientPackage) {
        let values: Vec<(&str, Vec<u8>)> = [
            "Skyline-Client.exe",
            "horizon-ctl.exe",
            "horizon-prepare.exe",
            "research-lock.json",
            "exporters/manifest.json",
            "LICENSE",
        ]
        .into_iter()
        .map(|name| {
            (
                name,
                if name.ends_with(".exe") {
                    [b"MZ".as_slice(), &[0u8; 1022]].concat()
                } else {
                    b"fixture".to_vec()
                },
            )
        })
        .collect();
        let files = values
            .iter()
            .map(|(name, bytes)| PackageFile {
                path: name.to_string(),
                bytes: bytes.len() as u64,
                sha256: hex::encode(Sha256::digest(bytes)),
            })
            .collect();
        let path = parent.join(format!("{}.zip", uuid::Uuid::new_v4()));
        let mut writer = zip::ZipWriter::new(File::create(&path).unwrap());
        for (name, bytes) in entries.unwrap_or(values) {
            writer
                .start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(&bytes).unwrap();
        }
        writer.finish().unwrap();
        let (sha256, bytes) = file_hash(&path).unwrap();
        let package = ClientPackage {
            id: "26.3".into(),
            minecraft: "26.3".into(),
            title: "Fixture".into(),
            file_name: format!("Skyline-Client-26.3-{}-windows-x86_64.zip", &sha256[..12]),
            sha256,
            bytes,
            files,
            source: None,
            upstream_commit: "a".repeat(40),
            includes_game_assets: false,
        };
        (path, package)
    }
    #[test]
    fn rejects_windows_paths_devices_and_aliases() {
        for name in [
            "../escape",
            "/absolute",
            "C:/file",
            "a\\b",
            "a//b",
            "a/./b",
            "a/../b",
            "NUL.txt",
            "sub/COM1",
            "file.",
            "file ",
            "a:b",
        ] {
            assert!(!safe_name(name), "{name}");
        }
        assert!(safe_name(
            "exporters/client/dev/horizonlab/parity/Example$Inner.class"
        ));
    }
    #[test]
    fn installs_the_exact_package_and_repairs_without_removing_user_data() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("clients");
        let world = temp.path().join("worlds/important-world");
        fs::create_dir_all(&world).unwrap();
        fs::write(world.join("level.dat"), b"original world").unwrap();
        let (archive, package) = sample_archive(temp.path(), None);
        let installed = install_archive(&archive, &root, &package, || Ok(())).unwrap();
        assert_eq!(
            fs::canonicalize(installed_folder(&root, &package).unwrap()).unwrap(),
            installed
        );
        verify_installed(&installed, &package).unwrap();
        fs::write(installed.join("horizon-ctl.exe"), b"damaged").unwrap();
        assert!(verify_installed(&installed, &package).is_err());
        install_archive(&archive, &root, &package, || Ok(())).unwrap();
        verify_installed(&installed, &package).unwrap();
        assert_eq!(
            fs::read(world.join("level.dat")).unwrap(),
            b"original world"
        );
        assert!(
            fs::read_dir(root)
                .unwrap()
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with("retained-"))
        );
    }
    #[test]
    fn a_changed_download_never_creates_an_installation() {
        let temp = tempfile::tempdir().unwrap();
        let (archive, package) = sample_archive(temp.path(), None);
        fs::OpenOptions::new()
            .append(true)
            .open(&archive)
            .unwrap()
            .write_all(b"changed")
            .unwrap();
        let root = temp.path().join("clients");
        assert!(install_archive(&archive, &root, &package, || Ok(())).is_err());
        assert!(!root.exists());
    }
    #[test]
    fn malformed_entries_do_not_replace_a_working_package() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("clients");
        let (archive, mut package) = sample_archive(temp.path(), None);
        let installed = install_archive(&archive, &root, &package, || Ok(())).unwrap();
        package.files[0].sha256 = "0".repeat(64);
        assert!(install_archive(&archive, &root, &package, || Ok(())).is_err());
        assert_eq!(fs::read(installed.join("LICENSE")).unwrap(), b"fixture");
        assert!(
            !fs::read_dir(&root)
                .unwrap()
                .flatten()
                .any(|entry| entry.file_name().to_string_lossy().starts_with(".staging-"))
        );
    }
    #[test]
    fn refuses_case_aliases_game_asset_claims_and_incomplete_manifests() {
        let temp = tempfile::tempdir().unwrap();
        let (_, package) = sample_archive(temp.path(), None);
        let mut duplicate = package.clone();
        duplicate.files.push(PackageFile {
            path: "license".into(),
            bytes: 7,
            sha256: "0".repeat(64),
        });
        assert!(duplicate.validate().is_err());
        let mut assets = package.clone();
        assets.includes_game_assets = true;
        assert!(assets.validate().is_err());
        let mut missing = package.clone();
        missing.files.remove(0);
        assert!(missing.validate().is_err());
    }
    #[test]
    fn rejects_an_unexpected_archive_path_without_writing_it() {
        let temp = tempfile::tempdir().unwrap();
        let entries = vec![("../outside", b"not a client".to_vec())];
        let (archive, package) = sample_archive(temp.path(), Some(entries));
        assert!(
            install_archive(&archive, &temp.path().join("clients"), &package, || Ok(())).is_err()
        );
        assert!(!temp.path().join("outside").exists());
    }
}
