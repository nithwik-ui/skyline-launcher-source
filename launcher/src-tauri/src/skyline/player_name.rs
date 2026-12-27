use std::fs;
use std::io::ErrorKind;
use std::path::Path;

const LOWERCASE_PROFILE: &str = "skyline-lowercase-player";

pub(super) fn for_server(username: &str, nickname: Option<&str>) -> Result<String, String> {
    let Some(nickname) = nickname else {
        return Ok(username.to_ascii_lowercase());
    };
    if !(3..=16).contains(&nickname.len())
        || !nickname
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
    {
        return Err("Invalid saved server nickname.".into());
    }
    Ok(nickname.to_owned())
}

pub(super) fn for_launch(
    home: &Path,
    username: &str,
    saved_server: bool,
) -> Result<String, String> {
    // The saved server profile supplies the exact spelling expected by that server.
    if saved_server || !username.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Ok(username.to_owned());
    }
    let marker = home.join(LOWERCASE_PROFILE);
    if !marker.is_file() {
        // Minecraft-compatible offline player IDs depend on the name's exact case.
        // Keep the name in use by an installation with existing singleplayer saves.
        let has_saves = match fs::read_dir(home.join("saves")) {
            Ok(mut entries) => entries.next().is_some(),
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(_) => true,
        };
        if has_saves {
            return Ok(username.to_owned());
        }
        // Keep this spelling when the first world is created and opened again.
        match fs::File::create_new(&marker) {
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::AlreadyExists && marker.is_file() => {}
            Err(error) => return Err(format!("Cannot save the local player name. {error}")),
        }
    }
    Ok(username.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_profile_defaults_to_lowercase_and_preserves_explicit_spelling() {
        assert_eq!(for_server("SKYLINE", None).unwrap(), "skyline");
        assert_eq!(for_server("SKYLINE", Some("Skyline")).unwrap(), "Skyline");
        assert!(for_server("SKYLINE", Some("invalid name")).is_err());
    }

    #[test]
    fn main_play_uses_lowercase_and_keeps_it_after_creating_a_world() {
        let home = tempfile::tempdir().unwrap();
        assert_eq!(
            for_launch(home.path(), "SKYLINE", false).unwrap(),
            "skyline"
        );
        fs::create_dir_all(home.path().join("saves/World")).unwrap();
        assert_eq!(
            for_launch(home.path(), "SKYLINE", false).unwrap(),
            "skyline"
        );
    }

    #[test]
    fn previous_worlds_and_saved_server_names_retain_their_original_identity() {
        let home = tempfile::tempdir().unwrap();
        fs::create_dir_all(home.path().join("saves/World")).unwrap();
        assert_eq!(
            for_launch(home.path(), "SKYLINE", false).unwrap(),
            "SKYLINE"
        );
        assert_eq!(for_launch(home.path(), "Skyline", true).unwrap(), "Skyline");
        assert_eq!(for_launch(home.path(), "skyline", true).unwrap(), "skyline");
        assert!(!home.path().join(LOWERCASE_PROFILE).exists());
    }
}
