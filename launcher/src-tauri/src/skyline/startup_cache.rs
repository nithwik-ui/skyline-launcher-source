use std::fs::{self, File};
use std::os::windows::fs::MetadataExt;
use std::path::Path;

const CACHE: &str = ".horizon-cache";
const REPARSE_POINT: u32 = 0x400;
const MAX_FILE_BYTES: u64 = 64 * 1024 * 1024;

/// Seed only disposable snapshots validated against the loaded game resources by
/// Horizon. Homes, mods, saves, and existing cache entries stay independent.
pub(super) fn seed(source_home: &Path, destination_home: &Path) {
    let source = source_home.join(CACHE);
    let destination = destination_home.join(CACHE);
    if !regular_directory(source_home)
        || !regular_directory(destination_home)
        || !regular_directory(&source)
        || !ensure_directory(&destination)
    {
        return;
    }
    for name in [
        "behaviours-v8.bin",
        "block-facts-v2.bin",
        "registry-v3.bin",
        "worldgen-blocks-v2.bin",
    ] {
        copy_snapshot(&source.join(name), &destination.join(name));
    }
    let sprites = source.join("resourcepacks");
    let target_sprites = destination.join("resourcepacks");
    if regular_directory(&sprites) && ensure_directory(&target_sprites) {
        copy_snapshot(
            &sprites.join("horizon-sprites.cache"),
            &target_sprites.join("horizon-sprites.cache"),
        );
    }
    let images = source.join("images");
    let target_images = destination.join("images");
    if !regular_directory(&images) || !ensure_directory(&target_images) {
        return;
    }
    if let Ok(entries) = fs::read_dir(images) {
        for entry in entries.flatten().take(128) {
            let name = entry.file_name();
            let valid = name
                .to_str()
                .and_then(|name| name.strip_suffix(".bin"))
                .is_some_and(|stem| {
                    stem.len() == 64 && stem.bytes().all(|b| b.is_ascii_hexdigit())
                });
            if valid {
                copy_snapshot(&entry.path(), &target_images.join(name));
            }
        }
    }
}

fn regular_directory(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_dir() && meta.file_attributes() & REPARSE_POINT == 0)
}

fn ensure_directory(path: &Path) -> bool {
    let _ = fs::create_dir(path);
    regular_directory(path)
}

fn copy_snapshot(source: &Path, destination: &Path) {
    if destination.symlink_metadata().is_ok() {
        return;
    }
    let Ok(meta) = source.symlink_metadata() else {
        return;
    };
    if !meta.is_file()
        || meta.file_attributes() & REPARSE_POINT != 0
        || !(1..=MAX_FILE_BYTES).contains(&meta.len())
    {
        return;
    }
    let Ok(mut input) = File::open(source) else {
        return;
    };
    let Ok(mut output) = File::create_new(destination) else {
        return;
    };
    if std::io::copy(&mut input, &mut output).is_err() {
        drop(output);
        let _ = fs::remove_file(destination);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_only_recognized_snapshots_without_replacing_profile_files() {
        let source = tempfile::tempdir().unwrap();
        let target = tempfile::tempdir().unwrap();
        fs::create_dir(source.path().join(CACHE)).unwrap();
        fs::create_dir(target.path().join(CACHE)).unwrap();
        fs::write(
            source.path().join(CACHE).join("registry-v3.bin"),
            b"registry",
        )
        .unwrap();
        fs::write(
            source.path().join(CACHE).join("block-facts-v2.bin"),
            b"other facts",
        )
        .unwrap();
        fs::write(source.path().join(CACHE).join("secret.txt"), b"unrelated").unwrap();
        fs::write(
            target.path().join(CACHE).join("block-facts-v2.bin"),
            b"own facts",
        )
        .unwrap();

        seed(source.path(), target.path());

        assert_eq!(
            fs::read(target.path().join(CACHE).join("registry-v3.bin")).unwrap(),
            b"registry"
        );
        assert_eq!(
            fs::read(target.path().join(CACHE).join("block-facts-v2.bin")).unwrap(),
            b"own facts"
        );
        assert!(!target.path().join(CACHE).join("secret.txt").exists());
    }
}
