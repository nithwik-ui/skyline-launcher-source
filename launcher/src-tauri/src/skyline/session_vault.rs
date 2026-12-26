use crate::auth::vault::SecretStore;
use crate::secrets::SecretString;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroizing;

// Keep in sync with the Windows uninstall hook. This entry is separate from
// the upstream accounts and from Skyline's site cookies.
const KEY: &str = "skyline-cloud-session";

#[derive(Serialize, Deserialize)]
struct Record<'a> {
    origin: &'a str,
    account_id: Uuid,
    refresh_token: &'a str,
    #[serde(default)]
    username: Option<&'a str>,
}

pub fn save(
    store: &dyn SecretStore,
    origin: &str,
    account_id: Uuid,
    refresh_token: &str,
    username: &str,
) -> Result<(), String> {
    let value = serde_json::to_string(&Record {
        origin,
        account_id,
        refresh_token,
        username: Some(username),
    })
    .map_err(|_| "Could not prepare the Skyline sign-in for Windows Credential Manager.")?;
    store
        .put(KEY, &SecretString::new(value))
        .map_err(|error| error.message)
}

pub fn load(
    store: &dyn SecretStore,
    origin: &str,
) -> Result<Option<(Uuid, Zeroizing<String>)>, String> {
    let Some(entry) = store.get(KEY).map_err(|error| error.message)? else {
        return Ok(None);
    };
    let record = serde_json::from_str::<Record<'_>>(entry.expose())
        .map_err(|_| "The saved Skyline sign-in could not be read. Sign in again to replace it.")?;
    if record.origin != origin || !(10..=2048).contains(&record.refresh_token.len()) {
        return Ok(None);
    }
    Ok(Some((
        record.account_id,
        Zeroizing::new(record.refresh_token.to_owned()),
    )))
}

pub fn username(store: &dyn SecretStore, origin: &str) -> Result<Option<String>, String> {
    let Some(entry) = store.get(KEY).map_err(|error| error.message)? else {
        return Ok(None);
    };
    Ok(serde_json::from_str::<Record<'_>>(entry.expose())
        .ok()
        .filter(|record| record.origin == origin)
        .and_then(|record| record.username)
        .map(str::to_ascii_lowercase))
}

pub fn clear(store: &dyn SecretStore) -> Result<(), String> {
    store.delete(KEY).map_err(|error| error.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::vault::MemoryStore;

    #[test]
    fn reload_rotates_and_sign_out_clears_only_skyline_session() {
        let store = MemoryStore::default();
        let origin = "https://skylinelauncher.xyz/";
        let account = Uuid::new_v4();
        store
            .put("unrelated", &SecretString::new("other fixture"))
            .unwrap();
        assert!(load(&store, origin).unwrap().is_none());
        save(&store, origin, account, "original-fixture-token", "Player").unwrap();
        assert!(load(&store, "https://other.example/").unwrap().is_none());
        assert_eq!(username(&store, origin).unwrap().as_deref(), Some("player"));
        let (found, token) = load(&store, origin).unwrap().unwrap();
        assert_eq!(found, account);
        assert_eq!(token.as_str(), "original-fixture-token");
        save(&store, origin, account, "rotated-fixture-token", "Player").unwrap();
        assert_eq!(
            load(&store, origin).unwrap().unwrap().1.as_str(),
            "rotated-fixture-token"
        );
        clear(&store).unwrap();
        clear(&store).unwrap();
        assert!(load(&store, origin).unwrap().is_none());
        assert!(store.get("unrelated").unwrap().is_some());
    }
}
