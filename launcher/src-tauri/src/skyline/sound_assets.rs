//! A successful preparation must actually leave event definitions and samples.
use std::path::Path;

pub(super) fn ready(resources: &Path) -> bool {
    [
        "assets/minecraft/sounds.json",
        "assets/minecraft/sounds/random/click.ogg",
    ]
    .iter()
    .all(|relative| {
        std::fs::metadata(resources.join(relative))
            .is_ok_and(|file| file.is_file() && file.len() > 0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_or_empty_sound_file_cannot_make_a_silent_install_ready() {
        let folder = tempfile::tempdir().unwrap();
        let assets = folder.path().join("assets/minecraft");
        std::fs::create_dir_all(assets.join("sounds/random")).unwrap();
        assert!(!ready(folder.path()));
        std::fs::write(assets.join("sounds.json"), b"{}").unwrap();
        assert!(!ready(folder.path()));
        std::fs::write(assets.join("sounds/random/click.ogg"), b"").unwrap();
        assert!(!ready(folder.path()));
        // This tests prepared-file presence, not audio decoding or output quality.
        std::fs::write(assets.join("sounds/random/click.ogg"), b"presence fixture").unwrap();
        assert!(ready(folder.path()));
    }
}
