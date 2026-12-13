//! One anonymous GA4 launch ping per Paiku process.
//!
//! This is the only exception to local-first no-telemetry: an install id and
//! `paiku_open`. Pack contents, terminal text, paths, and user properties are
//! not sent. Any failure is dropped. No retry and no dialog.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// GA4 measurement ID for the Paiku Mac launch stream.
pub const MEASUREMENT_ID: &str = "G-27JP58FFRN";
/// Measurement Protocol API secret. It lives in the binary on purpose (FR4).
pub const API_SECRET: &str = "e_A24dCVQbSIvPAsKmH9Ig";

const COLLECT_ORIGIN: &str = "https://www.google-analytics.com/mp/collect";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(3);

static LAUNCH_GATE: SendGate = SendGate::new();

/// POST target produced by [`build_collect_request`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CollectRequest {
    pub url: String,
    pub body: String,
}

/// `true` when startup should not ping. Any name starting with `PAIKU_DEV_SMOKE` skips.
pub fn should_attempt_ping(env_names: impl IntoIterator<Item = impl AsRef<OsStr>>) -> bool {
    !env_names.into_iter().any(|name| {
        name.as_ref()
            .to_string_lossy()
            .starts_with("PAIKU_DEV_SMOKE")
    })
}

/// First successful claim wins. Smoke names do not consume the claim.
pub struct SendGate {
    started: AtomicBool,
}

impl SendGate {
    pub const fn new() -> Self {
        Self {
            started: AtomicBool::new(false),
        }
    }

    pub fn claim(&self, env_names: impl IntoIterator<Item = impl AsRef<OsStr>>) -> bool {
        if !should_attempt_ping(env_names) {
            return false;
        }
        !self.started.swap(true, Ordering::SeqCst)
    }
}

/// Measurement Protocol URL and JSON body from FR3.
/// Empty or whitespace measurement id or secret returns `None` (no request).
pub fn build_collect_request(
    measurement_id: &str,
    api_secret: &str,
    client_id: &str,
) -> Option<CollectRequest> {
    let measurement_id = measurement_id.trim();
    let api_secret = api_secret.trim();
    if measurement_id.is_empty() || api_secret.is_empty() {
        return None;
    }
    let url = format!(
        "{COLLECT_ORIGIN}?measurement_id={measurement_id}&api_secret={api_secret}"
    );
    let body = format!(
        r#"{{"client_id":"{client_id}","events":[{{"name":"paiku_open","params":{{"engagement_time_msec":1}}}}]}}"#
    );
    Some(CollectRequest { url, body })
}

/// Read `~/.paiku/install-id`, or create it once. `None` when the file cannot be
/// read or created. A failed write does not return a fresh id for sending.
pub fn load_or_create_install_id(home: &Path) -> Option<String> {
    let path = home.join(".paiku").join("install-id");
    if path.exists() {
        return read_uuid_file(&path);
    }
    let parent = path.parent()?;
    if std::fs::create_dir_all(parent).is_err() {
        return None;
    }
    if path.exists() {
        return read_uuid_file(&path);
    }
    let id = uuid::Uuid::new_v4().to_string();
    if std::fs::write(&path, id.as_bytes()).is_err() {
        return None;
    }
    match read_uuid_file(&path) {
        Some(stored) if stored == id => Some(stored),
        _ => None,
    }
}

fn read_uuid_file(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    let id = text.trim();
    uuid::Uuid::parse_str(id).ok()?;
    Some(id.to_string())
}

/// One ping after the window can show. Not per tab or window. Off the UI thread.
pub fn send_launch_ping_once() {
    let names: Vec<OsString> = std::env::vars_os().map(|(name, _)| name).collect();
    if !LAUNCH_GATE.claim(names.iter().map(|name| name.as_os_str())) {
        return;
    }
    let _ = std::thread::Builder::new()
        .name("paiku-launch-ping".into())
        .spawn(|| {
            let _ = std::panic::catch_unwind(try_send);
        });
}

fn try_send() {
    // Unit tests compile this path but must not touch the network or a real home.
    #[cfg(not(test))]
    try_send_network();
}

#[cfg_attr(test, allow(dead_code))]
fn try_send_network() {
    if build_collect_request(MEASUREMENT_ID, API_SECRET, "0").is_none() {
        return;
    }
    let Some(home) = std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(PathBuf::from)
    else {
        return;
    };
    let Some(client_id) = load_or_create_install_id(&home) else {
        return;
    };
    let Some(request) = build_collect_request(MEASUREMENT_ID, API_SECRET, &client_id) else {
        return;
    };
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    runtime.block_on(async move {
        let Ok(client) = reqwest::Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .connect_timeout(REQUEST_TIMEOUT)
            .build()
        else {
            return;
        };
        let _ = client
            .post(request.url)
            .header("content-type", "application/json")
            .body(request.body)
            .send()
            .await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: &str = "22222222-2222-4222-8222-222222222222";

    #[test]
    fn builder_matches_measurement_protocol_body() {
        let request = build_collect_request(
            "G-27JP58FFRN",
            "e_A24dCVQbSIvPAsKmH9Ig",
            CLIENT,
        )
        .expect("configured request");
        assert_eq!(
            request.url,
            "https://www.google-analytics.com/mp/collect?measurement_id=G-27JP58FFRN&api_secret=e_A24dCVQbSIvPAsKmH9Ig"
        );
        assert_eq!(
            request.body,
            r#"{"client_id":"22222222-2222-4222-8222-222222222222","events":[{"name":"paiku_open","params":{"engagement_time_msec":1}}]}"#
        );
        let value: serde_json::Value = serde_json::from_str(&request.body).unwrap();
        let obj = value.as_object().unwrap();
        assert_eq!(obj.len(), 2);
        assert!(obj.get("user_id").is_none());
        assert!(obj.get("user_properties").is_none());
        let event = &value["events"][0];
        assert_eq!(event["name"], "paiku_open");
        assert_eq!(event.as_object().unwrap().len(), 2);
        let params = event["params"].as_object().unwrap();
        assert_eq!(params.len(), 1);
        assert_eq!(params["engagement_time_msec"], 1);
    }

    #[test]
    fn builder_trims_credentials() {
        let request = build_collect_request(" G-TEST ", " secret ", CLIENT).unwrap();
        assert_eq!(
            request.url,
            "https://www.google-analytics.com/mp/collect?measurement_id=G-TEST&api_secret=secret"
        );
    }

    #[test]
    fn empty_config_produces_no_request() {
        assert!(build_collect_request("", "secret", CLIENT).is_none());
        assert!(build_collect_request("   ", "secret", CLIENT).is_none());
        assert!(build_collect_request("\n\t", "secret", CLIENT).is_none());
        assert!(build_collect_request("G-TEST", "", CLIENT).is_none());
        assert!(build_collect_request("G-TEST", " \n\t", CLIENT).is_none());
        assert!(build_collect_request("  ", "  ", CLIENT).is_none());
    }

    #[test]
    fn constants_are_the_owner_stream() {
        assert_eq!(MEASUREMENT_ID, "G-27JP58FFRN");
        assert_eq!(API_SECRET, "e_A24dCVQbSIvPAsKmH9Ig");
        assert_ne!(MEASUREMENT_ID, "G-70KQ857ZNR");
        assert!(build_collect_request(MEASUREMENT_ID, API_SECRET, CLIENT).is_some());
    }

    #[test]
    fn missing_install_id_is_created_once() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let first = load_or_create_install_id(home).expect("created");
        let path = home.join(".paiku").join("install-id");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
        uuid::Uuid::parse_str(&first).unwrap();
        assert_eq!(load_or_create_install_id(home).as_deref(), Some(first.as_str()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), first);
    }

    #[test]
    fn existing_install_id_is_reused() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let path = home.join(".paiku").join("install-id");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let id = "11111111-1111-4111-8111-111111111111";
        std::fs::write(&path, format!("{id}\n")).unwrap();
        assert_eq!(load_or_create_install_id(home).as_deref(), Some(id));
        assert_eq!(load_or_create_install_id(home).as_deref(), Some(id));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), format!("{id}\n"));
    }

    #[test]
    fn failed_write_does_not_return_an_id() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        std::fs::write(home.join(".paiku"), b"not-a-directory").unwrap();
        assert!(load_or_create_install_id(home).is_none());
        assert!(load_or_create_install_id(home).is_none());
        assert!(!home.join(".paiku").join("install-id").exists());
    }

    #[test]
    fn unreadable_install_id_skips_without_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let path = home.join(".paiku").join("install-id");
        std::fs::create_dir_all(&path).unwrap();
        assert!(load_or_create_install_id(home).is_none());
        assert!(path.is_dir());
        assert!(load_or_create_install_id(home).is_none());
    }

    #[test]
    fn invalid_existing_id_is_not_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let path = home.join(".paiku").join("install-id");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, "not-a-uuid\n").unwrap();
        assert!(load_or_create_install_id(home).is_none());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "not-a-uuid\n");
    }

    #[test]
    fn smoke_env_skips_and_claim_is_once() {
        assert!(!should_attempt_ping(["PAIKU_DEV_SMOKE"]));
        assert!(!should_attempt_ping(["HOME", "PAIKU_DEV_SMOKE_SCROLL"]));
        assert!(!should_attempt_ping(["PAIKU_DEV_SMOKE_EVIDENCE"]));
        assert!(should_attempt_ping(["HOME", "PATH", "PAIKU_DEV_PTY_TRACE"]));
        assert!(should_attempt_ping(std::iter::empty::<&str>()));

        let gate = SendGate::new();
        assert!(!gate.claim(["PAIKU_DEV_SMOKE_UPDATER"]));
        assert!(gate.claim(["HOME"]));
        assert!(!gate.claim(["HOME"]));
        assert!(!gate.claim(std::iter::empty::<&str>()));
    }
}
