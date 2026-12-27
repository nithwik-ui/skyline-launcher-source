//! Verified HTTPS transport for Skyline accounts. No cloud credential ships here.
use reqwest::Url;
use serde_json::Value;
use std::time::Duration;

fn parse_origin(value: &str) -> Result<Url, String> {
    let url = Url::parse(value).map_err(|_| "Invalid Skyline account-service URL.")?;
    let local = match url.host() {
        Some(url::Host::Domain(host)) => {
            host == "localhost" || host.ends_with(".localhost") || !host.contains('.')
        }
        Some(url::Host::Ipv4(ip)) => {
            ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified()
        }
        Some(url::Host::Ipv6(ip)) => {
            ip.is_loopback()
                || ip.is_unspecified()
                || ip.is_unique_local()
                || ip.is_unicast_link_local()
        }
        None => true,
    };
    if url.scheme() != "https"
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
        || local
    {
        return Err("Skyline production accounts require a public HTTPS origin.".into());
    }
    Ok(url)
}

pub fn origin() -> Result<Option<Url>, String> {
    if let Some(value) = option_env!("SKYLINE_API_URL").filter(|value| !value.is_empty()) {
        return parse_origin(value).map(Some);
    }
    #[cfg(debug_assertions)]
    {
        Ok(None)
    }
    #[cfg(not(debug_assertions))]
    {
        Err("This Skyline package has no configured account service. Install the official release package.".into())
    }
}

pub fn is_cloud() -> Result<bool, String> {
    Ok(origin()?.is_some())
}

pub fn is_challenge_url(url: &Url) -> bool {
    origin()
        .ok()
        .flatten()
        .is_some_and(|base| base.origin() == url.origin() && url.path() == "/desktop/challenge/")
}

// Called from blocking command workers, never from the UI's async event loop.
pub fn post(path: &str, body: Value, token: Option<&str>) -> Result<Value, String> {
    post_with_timeout(path, body, token, Duration::from_secs(20))
}

pub(super) fn post_with_timeout(
    path: &str,
    body: Value,
    token: Option<&str>,
    timeout: Duration,
) -> Result<Value, String> {
    let (status, value) = request(path, body, token, timeout)?;
    if !status.is_success() {
        return Err(value
            .get("error")
            .and_then(Value::as_str)
            .filter(|text| text.len() <= 500)
            .unwrap_or("Skyline could not complete this account request.")
            .to_owned());
    }
    Ok(value)
}

pub fn post_response(
    path: &str,
    body: Value,
    token: Option<&str>,
) -> Result<(reqwest::StatusCode, Value), String> {
    request(path, body, token, Duration::from_secs(20))
}

fn request(
    path: &str,
    body: Value,
    token: Option<&str>,
    timeout: Duration,
) -> Result<(reqwest::StatusCode, Value), String> {
    if !path.starts_with("/api/desktop/") || path.contains(['?', '#', '\r', '\n']) {
        return Err("Invalid Skyline account operation.".into());
    }
    let base = origin()?.ok_or("A cloud account service is not configured.")?;
    let url = base
        .join(path)
        .map_err(|_| "Invalid Skyline account operation.")?;
    static CLIENT: std::sync::OnceLock<Result<reqwest::Client, &'static str>> =
        std::sync::OnceLock::new();
    let client = CLIENT
        .get_or_init(|| {
            crate::auth::http::builder(env!("CARGO_PKG_VERSION"))
                .https_only(true)
                .redirect(reqwest::redirect::Policy::none())
                .connect_timeout(Duration::from_secs(10))
                .user_agent(concat!("SkylineLauncher/", env!("CARGO_PKG_VERSION")))
                .build()
                .map_err(|_| "The secure Skyline account connection could not be created.")
        })
        .as_ref()
        .map_err(|error| *error)?;
    let token = token.map(str::to_owned);
    tauri::async_runtime::block_on(async move {
        let mut request = client.post(url).json(&body).timeout(timeout);
        if let Some(token) = token {
            request = request.bearer_auth(token);
        }
        let mut response = request.send().await.map_err(
            |_| "Could not reach Skyline securely. Check your connection and try again.",
        )?;
        let status = response.status();
        let mut bytes = Vec::new();
        while let Some(chunk) = response
            .chunk()
            .await
            .map_err(|_| "Skyline's reply was interrupted.")?
        {
            if bytes.len() + chunk.len() > 1048576 {
                return Err("Skyline's account reply exceeded its size limit.".into());
            }
            bytes.extend_from_slice(&chunk);
        }
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| "Skyline returned an invalid account reply.")?;
        Ok((status, value))
    })
}

#[cfg(test)]
mod tests {
    use super::parse_origin;
    #[test]
    fn account_origin_accepts_https_only_without_credentials_or_local_targets() {
        assert!(parse_origin("https://skylinelauncher.xyz").is_ok());
        for value in [
            "http://skylinelauncher.xyz",
            "https://localhost",
            "https://tauri.localhost",
            "https://127.0.0.1",
            "https://192.168.1.1",
            "https://[::1]",
            "https://user:pass@example.com",
            "https://example.com/api",
            "https://example.com/?secret=value",
            "https://example.com/#token",
        ] {
            assert!(parse_origin(value).is_err(), "{value}");
        }
    }
}
