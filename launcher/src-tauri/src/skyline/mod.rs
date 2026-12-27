//! Skyline's own identity and native Rust clients. No Microsoft or Fenek session is fabricated.
mod account_transport;
mod activity;
mod client_delivery;
mod client_package;
mod operation;
mod player_name;
pub(crate) mod releases;
mod runtime;
mod server_profile;
mod session_vault;
mod sound_assets;
mod startup_cache;
pub(crate) mod storage;
mod worlds;

use operation::{Operation, Update};
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;
use zeroize::Zeroizing;
static PENDING_LINK: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn game_busy() -> bool {
    activity::busy() || operation::busy()
}

pub fn queue_link(args: &[String]) -> bool {
    let Some(link) = args.iter().find(|arg| {
        arg.strip_prefix("skyline://play?ticket=")
            .is_some_and(|ticket| {
                ticket.len() == 43
                    && ticket
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            })
    }) else {
        return false;
    };
    if let Ok(mut pending) = PENDING_LINK.lock() {
        *pending = Some(link.clone());
        return true;
    }
    false
}

pub struct Skyline {
    session: Mutex<Option<Session>>,
    refresh: tokio::sync::Mutex<()>,
    operation: Mutex<Option<Arc<Operation>>>,
    vault: Arc<dyn crate::auth::vault::SecretStore>,
}

impl Default for Skyline {
    fn default() -> Self {
        Self {
            session: Mutex::default(),
            refresh: tokio::sync::Mutex::default(),
            operation: Mutex::default(),
            vault: crate::auth::vault::system_store(),
        }
    }
}

#[derive(Clone)]
struct Session {
    username: String,
    token: Zeroizing<String>,
    account_id: Option<uuid::Uuid>,
    refresh_token: Option<Zeroizing<String>>,
    expires: std::time::Instant,
}

pub(crate) fn is_challenge_url(url: &tauri::Url) -> bool {
    account_transport::is_challenge_url(url)
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeVersion {
    id: String,
    title: String,
    ready: bool,
    singleplayer_only: bool,
    note: String,
    installed: bool,
    downloadable: bool,
}

#[derive(Serialize)]
pub struct Status {
    username: Option<String>,
    versions: Vec<NativeVersion>,
    selection: Option<Selection>,
    #[serde(rename = "linkError")]
    link_error: Option<String>,
}
#[derive(Serialize)]
struct Selection {
    username: String,
    version: String,
}

fn prepared() -> Vec<NativeVersion> {
    runtime::installed_versions()
        .into_iter()
        .map(|id| NativeVersion {
            title: format!("Minecraft {id}"),
            ready: true,
            installed: true,
            downloadable: false,
            singleplayer_only: runtime::singleplayer_only(&id),
            note: if id == "26.4" {
                "Skyline Rust test build"
            } else {
                "Horizon Rust reference client"
            }
            .into(),
            id,
        })
        .collect()
}

fn local_versions() -> Result<Vec<NativeVersion>, String> {
    let mut rows = prepared();
    for version in client_delivery::catalog()? {
        if let Some(current) = rows.iter_mut().find(|current| current.id == version.id) {
            if !current.ready || version.ready {
                *current = version;
            }
        } else {
            rows.push(version);
        }
    }
    Ok(rows)
}

#[tauri::command]
pub async fn skyline_catalog() -> Result<Vec<NativeVersion>, String> {
    tauri::async_runtime::spawn_blocking(releases::catalog)
        .await
        .map_err(|_| "The Rust release catalog did not respond.".to_owned())?
}

#[tauri::command]
pub async fn skyline_data(
    state: State<'_, Skyline>,
    action: String,
    payload: serde_json::Value,
) -> Result<serde_json::Value, String> {
    let (username, token) = credentials(&state).await?;
    if action.len() > 40 || !action.bytes().all(|c| c.is_ascii_lowercase() || c == b'.') {
        return Err("Invalid Skyline action.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        if action == "skin.get" {
            let mut skin = runtime::api(
                "/api/desktop/data",
                serde_json::json!({"action":"skin.get","payload":{}}),
                Some(token.as_str()),
            )?;
            if skin.get("png").is_none_or(|v| v.is_null()) {
                skin["preview"] = serde_json::json!(runtime::default_skin());
            }
            return Ok(skin);
        }
        if action == "worlds.list" {
            return Ok(serde_json::json!({"worlds":worlds::list(&username)?}));
        }
        if action == "worlds.import" {
            let version = payload
                .get("version")
                .and_then(|v| v.as_str())
                .ok_or("Choose a Rust version.")?;
            let id = payload
                .get("id")
                .and_then(|v| v.as_str())
                .ok_or("Choose a local world.")?;
            let home =
                if let Some(installation) = payload.get("installation").and_then(|v| v.as_str()) {
                    let saved = runtime::api(
                        "/api/desktop/data",
                        serde_json::json!({"action":"instances.get","payload":{"id":installation}}),
                        Some(token.as_str()),
                    )?;
                    if saved.get("version").and_then(|v| v.as_str()) != Some(version) {
                        return Err("Choose the installation's own Rust version.".into());
                    }
                    releases::instance_home(&username, installation, version)?
                } else {
                    runtime::instance_folder(&username, version)?
                };
            return worlds::import(
                &username,
                id,
                &home,
                payload.get("acknowledge").and_then(|v| v.as_bool()) == Some(true),
            );
        }
        runtime::api(
            "/api/desktop/data",
            serde_json::json!({"action":action,"payload":payload}),
            Some(token.as_str()),
        )
    })
    .await
    .map_err(|_| "The Skyline service did not respond.".to_owned())?
}

#[tauri::command]
pub async fn skyline_mods(
    state: State<'_, Skyline>,
    action: String,
    kind: String,
    query: String,
    project: Option<String>,
    installation: Option<String>,
    version: Option<String>,
) -> Result<serde_json::Value, String> {
    let (username, token) = credentials(&state).await?;
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(ref id) = installation {
            let instance = runtime::api(
                "/api/desktop/data",
                serde_json::json!({"action":"instances.get","payload":{"id":id}}),
                Some(token.as_str()),
            )?;
            if instance.get("version").and_then(|v| v.as_str()) != version.as_deref() {
                return Err("Choose the installation's actual Rust version.".into());
            }
        }
        releases::mods(
            &username,
            &action,
            &kind,
            &query,
            project.as_deref(),
            installation.as_deref(),
            version.as_deref(),
        )
    })
    .await
    .map_err(|_| "The native mod operation did not finish.".to_owned())?
}

#[tauri::command]
pub async fn skyline_native_build(
    state: State<'_, Skyline>,
    installation: String,
    version: String,
    trust: bool,
    backups: bool,
    reset: Option<bool>,
) -> Result<String, String> {
    let (username, token) = credentials(&state).await?;
    tauri::async_runtime::spawn_blocking(move || {
        let saved = runtime::api(
            "/api/desktop/data",
            serde_json::json!({"action":"instances.get","payload":{"id":installation}}),
            Some(token.as_str()),
        )?;
        if saved.get("version").and_then(|v| v.as_str()) != Some(version.as_str()) {
            return Err("Choose the installation's matching Rust version.".into());
        }
        if reset == Some(true) {
            releases::use_base(&installation, &version)
        } else {
            releases::build_native(&username, &installation, &version, trust, backups)
        }
    })
    .await
    .map_err(|_| "The native SDK build did not finish.".to_owned())?
}

#[tauri::command]
pub fn skyline_cancel(state: State<'_, Skyline>) -> Result<(), String> {
    if let Some(operation) = state
        .operation
        .lock()
        .map_err(|_| "Skyline operation state is busy.")?
        .as_ref()
    {
        operation.cancel();
    }
    Ok(())
}

async fn operation_credentials(
    state: &Skyline,
    operation: &Operation,
) -> Result<(String, Zeroizing<String>), String> {
    // Session rotation must finish even if the game operation was cancelled.
    let credentials = credentials(state).await;
    operation.check()?;
    credentials
}

#[tauri::command]
pub async fn skyline_install<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Skyline>,
    version: String,
) -> Result<String, String> {
    let guard = Operation::start(&state.operation)?;
    let operation = guard.operation.clone();
    let _ = operation_credentials(&state, &operation).await?;
    tauri::async_runtime::spawn_blocking(move || {
        releases::install(&version, &operation, &|update| {
            operation::emit(&app, update)
        })
    })
    .await
    .map_err(|_| "Rust client installation did not finish.".to_owned())?
}

fn minecraft_folder(minecraft: &str) -> Result<std::path::PathBuf, String> {
    if !minecraft.trim().is_empty() {
        return Ok(std::path::PathBuf::from(minecraft.trim()));
    }
    std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .map(|p| p.join(".minecraft"))
        .filter(|p| p.is_dir())
        .ok_or_else(|| "Choose the folder containing your matching Minecraft installation under Manage versions.".into())
}

#[tauri::command]
pub async fn skyline_prepare<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Skyline>,
    minecraft: String,
    version: String,
    server_jar: Option<String>,
    java_home: Option<String>,
) -> Result<String, String> {
    let guard = Operation::start(&state.operation)?;
    let operation = guard.operation.clone();
    let _ = operation_credentials(&state, &operation).await?;
    let folder = minecraft_folder(&minecraft)?;
    tauri::async_runtime::spawn_blocking(move || {
        releases::prepare(
            &version,
            &folder,
            server_jar.as_deref(),
            java_home.as_deref(),
            &operation,
            &|update| operation::emit(&app, update),
        )
    })
    .await
    .map_err(|_| "Preparing local game files did not finish.".to_owned())?
}

fn current_session(state: &Skyline) -> Result<Option<Session>, String> {
    Ok(state
        .session
        .lock()
        .map_err(|_| "The Skyline session is busy.")?
        .clone())
}

fn clear_session(state: &Skyline) -> Result<Option<Session>, String> {
    if account_transport::is_cloud()? {
        session_vault::clear(state.vault.as_ref())?;
    }
    Ok(state
        .session
        .lock()
        .map_err(|_| "The Skyline session is busy.")?
        .take())
}

// The caller holds the refresh lock so simultaneous startup reads or a sign-out
// cannot reuse a rotating token or restore a session after it has been cleared.
async fn restore_session(state: &Skyline) -> Result<Option<Session>, String> {
    let current = current_session(state)?;
    let Some(origin) = account_transport::origin()? else {
        return Ok(current);
    };
    let (account_id, token) = if let Some(session) = current {
        if std::time::Instant::now() < session.expires {
            return Ok(Some(session));
        }
        (
            session
                .account_id
                .ok_or("The Skyline account ID is missing.")?,
            session
                .refresh_token
                .ok_or("Sign in to Skyline again to renew your session.")?,
        )
    } else {
        let Some(saved) = session_vault::load(state.vault.as_ref(), origin.as_str())? else {
            return Ok(None);
        };
        saved
    };
    let login = tauri::async_runtime::spawn_blocking(move || runtime::refresh(token.as_str()))
        .await
        .map_err(|_| "Skyline session renewal did not finish.")??;
    let Some(login) = login else {
        clear_session(state)?;
        return Ok(None);
    };
    if login.account_id != Some(account_id) {
        clear_session(state)?;
        return Err("The renewed account did not match. Sign in again.".into());
    }
    remember_login(state, login)?;
    current_session(state)
}

async fn credentials(state: &Skyline) -> Result<(String, Zeroizing<String>), String> {
    let _refresh = state.refresh.lock().await;
    let session = restore_session(state)
        .await?
        .ok_or("Sign in with your Skyline account first.")?;
    // The display name remains the registered username. Local saves and native
    // installation namespaces use the permanent cloud account ID.
    let key = session
        .account_id
        .map(|id| id.to_string())
        .unwrap_or_else(|| session.username.to_ascii_lowercase());
    Ok((key, session.token))
}

#[tauri::command]
pub async fn skyline_status(
    state: State<'_, Skyline>,
    cached: Option<bool>,
) -> Result<Status, String> {
    if cached == Some(true) {
        let username = match (current_session(&state)?, account_transport::origin()?) {
            (Some(session), _) => Some(session.username),
            (None, Some(origin)) => session_vault::username(state.vault.as_ref(), origin.as_str())?,
            (None, None) => None,
        };
        return Ok(Status {
            username,
            versions: local_versions()?,
            selection: None,
            link_error: None,
        });
    }
    tauri::async_runtime::spawn_blocking(runtime::ensure_service)
        .await
        .map_err(|_| "Could not start the Skyline service.".to_owned())??;
    let pending = PENDING_LINK
        .lock()
        .map_err(|_| "The launch link is busy.".to_owned())?
        .take();
    let (selection, link_error) = if let Some(link) = pending {
        match tauri::async_runtime::spawn_blocking(move || runtime::redeem(&link)).await {
            Ok(Ok(account)) => (
                Some(Selection {
                    username: account.username,
                    version: account.version,
                }),
                None,
            ),
            Ok(Err(error)) => (None, Some(error)),
            Err(_) => (
                None,
                Some(
                    "The website launch link could not be read. Select a Rust version in Skyline."
                        .into(),
                ),
            ),
        }
    } else {
        (None, None)
    };
    let username = {
        let _refresh = state.refresh.lock().await;
        match restore_session(&state).await? {
            Some(session) => {
                if account_transport::is_cloud()? {
                    Some(session.username)
                } else {
                    let token = session.token;
                    let result: serde_json::Value = reqwest::Client::new()
                        .get("http://127.0.0.1:43861/api/session")
                        .bearer_auth(token.as_str())
                        .timeout(std::time::Duration::from_secs(8))
                        .send()
                        .await
                        .map_err(|_| "The Skyline account service is unavailable.".to_owned())?
                        .json()
                        .await
                        .map_err(|_| "Invalid Skyline session response.".to_owned())?;
                    let username = result
                        .get("username")
                        .and_then(|value| value.as_str())
                        .map(str::to_owned);
                    if username.is_none() {
                        clear_session(&state)?;
                    }
                    username
                }
            }
            None => None,
        }
    };
    Ok(Status {
        username,
        versions: local_versions()?,
        selection,
        link_error,
    })
}

#[tauri::command]
pub async fn skyline_sign_in(
    state: State<'_, Skyline>,
    username: String,
    password: String,
    captcha_token: Option<String>,
) -> Result<String, String> {
    let username = username.trim().to_owned();
    let valid_name = (3..=16).contains(&username.len())
        && username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_');
    let valid_email = username.encode_utf16().count() <= 254
        && username.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty()
                && domain.contains('.')
                && !domain.contains('@')
                && !username
                    .chars()
                    .any(|c| c.is_whitespace() || c.is_control())
        });
    if !(valid_name || valid_email) || !(12..=128).contains(&password.encode_utf16().count()) {
        return Err("Enter your Skyline username or email and password.".into());
    }
    let _refresh = state.refresh.lock().await;
    let secret = Zeroizing::new(password);
    let login = tauri::async_runtime::spawn_blocking(move || {
        runtime::ensure_service()?;
        runtime::login(&username, secret.as_str(), captcha_token.as_deref())
    })
    .await
    .map_err(|_| "Skyline sign-in did not finish.".to_owned())??;
    remember_login(&state, login)
}

fn remember_login(state: &Skyline, login: runtime::Login) -> Result<String, String> {
    let origin = account_transport::origin()?;
    let valid_token = if origin.is_some() {
        let parts: Vec<_> = login.token.split('.').collect();
        login.token.len() <= 10000
            && parts.len() == 3
            && parts.iter().all(|part| {
                !part.is_empty()
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
            })
            && login.account_id.is_some()
            && login
                .expires_in
                .is_some_and(|seconds| seconds > 0 && seconds <= 86400)
            && login
                .refresh_token
                .as_ref()
                .is_some_and(|value| (10..=2048).contains(&value.len()))
    } else {
        login.token.len() == 43
            && login
                .token
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
    };
    if !(3..=16).contains(&login.username.len())
        || !login
            .username
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        || !valid_token
    {
        return Err("Invalid Skyline account response.".into());
    }
    if let (Some(origin), Some(account), Some(refresh)) =
        (origin, login.account_id, login.refresh_token.as_deref())
    {
        session_vault::save(
            state.vault.as_ref(),
            origin.as_str(),
            account,
            refresh,
            &login.username,
        )?;
    }
    let username = login.username.clone();
    *state
        .session
        .lock()
        .map_err(|_| "The Skyline session is busy.".to_owned())? = Some(Session {
        username: login.username,
        token: Zeroizing::new(login.token),
        account_id: login.account_id,
        refresh_token: login.refresh_token.map(Zeroizing::new),
        expires: std::time::Instant::now()
            + std::time::Duration::from_secs(login.expires_in.unwrap_or(86400).saturating_sub(45)),
    });
    Ok(username)
}

async fn signup_request(
    path: &'static str,
    body: serde_json::Value,
) -> Result<serde_json::Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        runtime::ensure_service()?;
        runtime::api(path, body, None)
    })
    .await
    .map_err(|_| "Skyline account verification did not finish.".to_owned())?
}

#[tauri::command]
pub async fn skyline_signup_check(username: String) -> Result<serde_json::Value, String> {
    if username.len() > 64 {
        return Err("Use 3–16 letters, numbers or underscores.".into());
    }
    signup_request(
        "/api/desktop/signup/availability",
        serde_json::json!({"username": username}),
    )
    .await
}

#[tauri::command]
pub async fn skyline_signup_code(
    username: String,
    email: String,
    password: String,
    terms: bool,
    captcha_token: Option<String>,
) -> Result<serde_json::Value, String> {
    let secret = Zeroizing::new(password);
    if username.len() > 64
        || email.encode_utf16().count() > 254
        || !(12..=128).contains(&secret.encode_utf16().count())
        || !terms
    {
        return Err(
            "Enter your account details, use a 12–128 character password, and accept the terms."
                .into(),
        );
    }
    signup_request(
        "/api/desktop/signup/code",
        serde_json::json!({
            "username": username, "email": email, "password": secret.as_str(), "terms": terms, "captchaToken":captcha_token
        }),
    )
    .await
}

#[tauri::command]
pub async fn skyline_signup_verify(
    state: State<'_, Skyline>,
    email: String,
    code: String,
) -> Result<String, String> {
    if email.encode_utf16().count() > 254
        || !(6..=10).contains(&code.len())
        || !code.bytes().all(|c| c.is_ascii_digit())
    {
        return Err("Enter the complete verification code from your email.".into());
    }
    let _refresh = state.refresh.lock().await;
    let result = signup_request(
        "/api/desktop/signup/verify",
        serde_json::json!({"email":email,"code":code}),
    )
    .await?;
    let login = serde_json::from_value(result)
        .map_err(|_| "Invalid account-verification response.".to_owned())?;
    remember_login(&state, login)
}

#[tauri::command]
pub async fn skyline_signup_resend(
    email: String,
    captcha_token: Option<String>,
) -> Result<serde_json::Value, String> {
    if email.encode_utf16().count() > 254 {
        return Err("Enter a valid email address.".into());
    }
    signup_request(
        "/api/desktop/signup/resend",
        serde_json::json!({"email":email,"captchaToken":captcha_token}),
    )
    .await
}

#[tauri::command]
pub async fn skyline_signup_test_code(email: String) -> Result<serde_json::Value, String> {
    if !cfg!(debug_assertions) || account_transport::is_cloud()? {
        return Err("Test verification codes are unavailable in this package.".into());
    }
    if email.encode_utf16().count() > 254 {
        return Err("Enter a valid email address.".into());
    }
    signup_request(
        "/api/desktop/signup/test-code",
        serde_json::json!({"email":email}),
    )
    .await
}

#[tauri::command]
pub async fn skyline_sign_out(state: State<'_, Skyline>) -> Result<Option<String>, String> {
    let _refresh = state.refresh.lock().await;
    if let Some(session) = clear_session(&state)? {
        let remote = tauri::async_runtime::spawn_blocking(move || {
            runtime::api(
                "/api/desktop/logout",
                serde_json::json!({}),
                Some(session.token.as_str()),
            )
        })
        .await;
        if !matches!(remote, Ok(Ok(_))) {
            return Ok(Some(
                "Signed out on this PC. Skyline could not confirm sign-out with the server.".into(),
            ));
        }
    }
    Ok(None)
}

#[tauri::command]
pub async fn skyline_play<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    state: State<'_, Skyline>,
    version: String,
    installation: Option<String>,
    server: Option<String>,
) -> Result<String, String> {
    let guard = Operation::start(&state.operation)?;
    let operation = guard.operation.clone();
    operation::emit(
        &app,
        Update::Launch {
            message: "Checking your Skyline sign-in…",
            step: 1,
        },
    );
    let (_, token) = operation_credentials(&state, &operation).await?;
    let app_state = app.state::<crate::state::AppState>();
    let permit = Arc::new(
        app_state
            .activity()
            .try_acquire(
                crate::storage::models::OperationKind::Launch,
                None,
                uuid::Uuid::new_v4().to_string(),
            )
            .map_err(|error| error.message)?,
    );
    tauri::async_runtime::spawn_blocking(move || {
        let progress = |update: Update<'_>| operation::emit(&app, update);
        operation.check()?;
        let fetch = |action, id: &str| {
            runtime::api(
                "/api/desktop/data",
                serde_json::json!({"action":action,"payload":{"id":id}}),
                Some(token.as_str()),
            )
        };
        // Resolve the online profile while the local build is checked or prepared.
        let (mut build, mut account, skin, saved_installation, saved_server) =
            std::thread::scope(|scope| {
                let account = scope.spawn(|| runtime::account_for(token.as_str(), &version));
                let saved_installation = installation.as_deref().map(|id| {
                    let fetch = &fetch;
                    scope.spawn(move || fetch("instances.get", id))
                });
                let saved_server = server.as_deref().map(|id| {
                    let fetch = &fetch;
                    scope.spawn(move || fetch("servers.get", id))
                });
                let skin = scope.spawn(|| runtime::launch_skin(token.as_str()));
                let build = match runtime::load_build(&version) {
                    Ok(build) => build,
                    Err(_) => {
                        releases::prepare(
                            &version,
                            &minecraft_folder("")?,
                            None,
                            None,
                            &operation,
                            &progress,
                        )?;
                        runtime::load_build(&version)?
                    }
                };
                operation.check()?;
                let account = account
                    .join()
                    .map_err(|_| "Could not read the Skyline account.")??;
                let saved_installation = saved_installation
                    .map(|task| {
                        task.join()
                            .map_err(|_| "Could not read the Skyline installation.")?
                    })
                    .transpose()?;
                let saved_server = saved_server
                    .map(|task| {
                        task.join()
                            .map_err(|_| "Could not read the saved Skyline server.")?
                    })
                    .transpose()?;
                Ok::<_, String>((
                    build,
                    account,
                    skin.join().unwrap_or_default(),
                    saved_installation,
                    saved_server,
                ))
            })?;
        let _preparation = activity::GameActivity::preparing();
        operation.check()?;
        if let Some(saved) = saved_installation {
            if saved.get("version").and_then(|v| v.as_str()) != Some(version.as_str()) {
                return Err("The selected installation uses another Rust version.".into());
            }
        }
        let default_client = build.client.clone();
        if let Some(ref id) = installation {
            if let Some(program) = releases::program_for(id, &version)? {
                build.client = program;
            }
        }
        let native_home = match installation.as_deref() {
            Some(id) => Some(releases::instance_home(
                &account.storage_key(),
                id,
                &version,
            )?),
            _ => None,
        };
        let default_home = runtime::instance_folder(&account.storage_key(), &version)?;
        let mut home = match native_home.clone() {
            Some(path) => path,
            None => default_home.clone(),
        };
        let server_address = if let (Some(id), Some(profile)) = (server.as_deref(), saved_server) {
            let address = profile
                .get("address")
                .and_then(|value| value.as_str())
                .filter(|value| value.len() <= 255)
                .ok_or("Invalid saved server address.")?
                .to_owned();
            let profile_id = uuid::Uuid::parse_str(id).map_err(|_| "Invalid server profile.")?;
            account.username = player_name::for_server(
                &account.username,
                profile.get("nickname").and_then(|value| value.as_str()),
            )?;
            home = server_profile::home(&home, &profile_id, &account.username)?;
            Some(address)
        } else {
            None
        };
        operation.check()?;
        let share_startup_cache = build.client == default_client && home != default_home;
        if share_startup_cache {
            startup_cache::seed(&default_home, &home);
        }
        let cache_home = home.clone();
        let icon = runtime::game_icon(&build, &home);
        let lifecycle = app.clone();
        let presence_owner = account.storage_key();
        let presence_version = account.version.clone();
        runtime::play(
            &account,
            &build,
            installation.as_deref(),
            &skin,
            Some(&home),
            server_address.as_deref(),
            &operation,
            progress,
            move |pid| {
                let app = lifecycle.clone();
                let play_permit = Arc::clone(&permit);
                let icon = icon.clone();
                let presence_owner = presence_owner.clone();
                let presence_version = presence_version.clone();
                let cache_home = cache_home.clone();
                let default_home = default_home.clone();
                let game_activity = activity::GameActivity::running();
                std::thread::spawn(move || {
                    let _permit = play_permit;
                    let _game_activity = game_activity;
                    use sysinfo::{Pid, ProcessesToUpdate, System};
                    let pid = Pid::from_u32(pid);
                    let mut system = System::new();
                    system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
                    let Some(start) = system.process(pid).map(|p| p.start_time()) else {
                        return;
                    };
                    game_presence(
                        app.clone(),
                        presence_owner,
                        presence_version,
                        pid.as_u32(),
                        start,
                    );
                    let game_icon =
                        icon.and_then(|path| close_button::GameIcon::set(pid.as_u32(), &path));
                    close_button::skyline_title(pid.as_u32());
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.hide();
                    }
                    loop {
                        std::thread::sleep(std::time::Duration::from_secs(1));
                        system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
                        if system.process(pid).map(|p| p.start_time()) != Some(start) {
                            break;
                        }
                        if close_button::skyline_title(pid.as_u32())
                            && let Some(icon) = &game_icon
                        {
                            icon.apply(pid.as_u32());
                        }
                    }
                    if share_startup_cache {
                        startup_cache::seed(&cache_home, &default_home);
                    }
                    if let Some(window) = app.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                    let _ = app.emit(
                        "skyline-launch-progress",
                        "Game closed. Ready to play again.",
                    );
                    let _ = app.emit("skyline-game-closed", ());
                });
            },
        )
    })
    .await
    .map_err(|_| "The native client launch did not finish.".to_owned())?
}

// Keep managed sessions refreshed during long games. The window/process monitor
// runs separately, so a slow network cannot delay restoring the launcher.
fn game_presence<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    owner: String,
    game: String,
    pid: u32,
    started: u64,
) {
    tauri::async_runtime::spawn(async move {
        use sysinfo::{Pid, ProcessesToUpdate, System};
        let pid = Pid::from_u32(pid);
        let run = uuid::Uuid::new_v4().to_string();
        let mut system = System::new();
        loop {
            system.refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
            let alive = system.process(pid).map(|process| process.start_time()) == Some(started);
            let auth = {
                let state = app.state::<Skyline>();
                credentials(&state).await
            };
            let Ok((current_owner, token)) = auth else {
                break;
            };
            if current_owner != owner {
                break;
            }
            let payload = serde_json::json!({"action":if alive {"presence.game"} else {"presence.clear"},"payload":{"run":run,"game":game}});
            let _ = tauri::async_runtime::spawn_blocking(move || {
                runtime::api("/api/desktop/data", payload, Some(token.as_str()))
            })
            .await;
            if !alive {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
        }
    });
}

#[tauri::command]
pub async fn skyline_open_page<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    page: String,
) -> Result<(), String> {
    let path = match page.as_str() {
        "signup" => "/signup/",
        "recovery" => "/recover/",
        "account" => "/account/",
        "website" => "/",
        "terms" => "/terms/",
        "privacy" => "/privacy/",
        _ => return Err("Unknown Skyline page.".into()),
    };
    tauri::async_runtime::spawn_blocking(runtime::ensure_service)
        .await
        .map_err(|_| "Could not start Skyline.".to_owned())??;
    let origin = account_transport::origin()?
        .map(|url| url.as_str().trim_end_matches('/').to_owned())
        .unwrap_or_else(|| "http://127.0.0.1:43861".into());
    app.opener()
        .open_url(format!("{origin}{path}"), None::<&str>)
        .map_err(|_| "Could not open the Skyline website.".to_owned())
}
