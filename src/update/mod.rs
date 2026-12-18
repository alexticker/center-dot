//! Self-updater built on `nsh-updater` (`Config`, `Manifest`, `Download`, `platform`)
//! and `nsh_core::restart`, with streaming WinHTTP transport and async NSH task wakeups.
mod http;
mod install;
pub use install::{clean_leftovers, clean_previous};

use nsh_updater::{Available, Config, Download};
use std::{
    collections::VecDeque,
    future::Future,
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll, Waker},
    thread,
};

pub const APP_ID: &str = "com.alexticker.center-dot";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ARCH: &str = if cfg!(target_arch = "aarch64") {
    "arm64"
} else {
    "x64"
};
const MANIFEST_LIMIT: usize = 512 * 1024;
const SIGNATURE_LIMIT: usize = 4096;
const BINARY_LIMIT: u64 = 64 * 1024 * 1024;
const REPO: &str = "alexticker/center-dot";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Network,
    RateLimit,
    Missing,
    Invalid,
    Checksum,
    Install,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub version: String,
    pub notes: Option<String>,
    url: String,
    sha256: String,
    size: Option<u64>,
}

impl Package {
    pub fn display_tag(&self) -> String {
        if self.version.starts_with('v') {
            self.version.clone()
        } else {
            format!("v{}", self.version)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum State {
    #[default]
    Idle,
    Checking,
    Current,
    Unpublished,
    Available(Package),
    Downloading(u8),
    Failed(Error),
}

pub enum UpdateEvent {
    State(State),
    Installed,
}

fn updater_config() -> Config {
    let mut cfg = Config::default();
    cfg.id = APP_ID.to_owned();
    cfg.version = VERSION.to_owned();
    cfg.name = Some("CenterDot".to_owned());
    cfg.github = Some(REPO.to_owned());
    cfg
}

fn package_from_available(available: Available) -> Result<Package, Error> {
    let sha256 = available.sha256.ok_or(Error::Checksum)?;
    if let Some(size) = available.size
        && !(65536..=BINARY_LIMIT).contains(&size)
    {
        return Err(Error::Invalid);
    }
    Ok(Package {
        version: available.version,
        notes: available.notes,
        url: available.url,
        sha256,
        size: available.size,
    })
}

fn check_manifest(
    cfg: &Config,
    manifest: &[u8],
    signature: Option<&[u8]>,
    platform: &str,
) -> Result<State, Error> {
    match cfg.check(manifest, signature, platform) {
        Ok(Some(available)) => Ok(State::Available(package_from_available(available)?)),
        Ok(None) => Ok(State::Current),
        Err(nsh_updater::Error::Manifest(_)) => Err(Error::Invalid),
        Err(nsh_updater::Error::Config(_)) => Err(Error::Invalid),
        Err(nsh_updater::Error::Download(_)) => Err(Error::Checksum),
        Err(nsh_updater::Error::Install(_) | nsh_updater::Error::Io(_)) => Err(Error::Install),
    }
}

fn check() -> Result<State, Error> {
    let cfg = updater_config();
    let manifest_url = cfg.manifest_url();
    let manifest = match http::get_https(&manifest_url, MANIFEST_LIMIT) {
        Ok(bytes) => bytes,
        Err(Error::Missing) => return Ok(State::Unpublished),
        Err(e) => return Err(e),
    };
    let signature = match cfg.signature_url() {
        Some(url) => Some(http::get_https(&url, SIGNATURE_LIMIT)?),
        None => None,
    };
    check_manifest(
        &cfg,
        &manifest,
        signature.as_deref(),
        &nsh_updater::platform(),
    )
}

fn download_verified(pkg: &Package, mut progress: impl FnMut(u8)) -> Result<Vec<u8>, Error> {
    let cap = pkg.size.unwrap_or(BINARY_LIMIT).min(BINARY_LIMIT);
    let mut verifier = Download::new(&pkg.sha256, pkg.size);
    let mut bytes = Vec::with_capacity(pkg.size.unwrap_or(0).min(16 * 1024 * 1024) as usize);
    let mut last_pct = 0u8;

    http::stream_https(&pkg.url, |chunk| {
        let received = verifier.update(chunk).map_err(|_| Error::Checksum)?;
        if received > cap {
            return Err(Error::Invalid);
        }
        bytes.extend_from_slice(chunk);
        if let Some(total) = pkg.size
            && total > 0
        {
            let pct = ((received.saturating_mul(100)) / total).min(100) as u8;
            if pct != last_pct {
                progress(pct);
                last_pct = pct;
            }
        }
        Ok(())
    })?;

    verifier.finish().map_err(|_| Error::Checksum)?;
    Ok(bytes)
}

/// Minimal thread-safe async channel that wakes NSH's single-threaded executor directly.
struct QueueInner<T> {
    items: VecDeque<T>,
    closed: bool,
    waker: Option<Waker>,
}

pub struct AsyncRx<T>(Arc<Mutex<QueueInner<T>>>);

impl<T> AsyncRx<T> {
    pub fn next(&self) -> impl Future<Output = Option<T>> + '_ {
        struct NextFut<'a, T>(&'a Arc<Mutex<QueueInner<T>>>);
        impl<T> Future for NextFut<'_, T> {
            type Output = Option<T>;
            fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<T>> {
                let mut g = self.0.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(item) = g.items.pop_front() {
                    Poll::Ready(Some(item))
                } else if g.closed {
                    Poll::Ready(None)
                } else {
                    g.waker = Some(cx.waker().clone());
                    Poll::Pending
                }
            }
        }
        NextFut(&self.0)
    }
}

fn async_channel<T: Send + 'static>() -> (
    impl Fn(T) + Send + 'static,
    impl FnOnce() + Send + 'static,
    AsyncRx<T>,
) {
    let inner = Arc::new(Mutex::new(QueueInner {
        items: VecDeque::new(),
        closed: false,
        waker: None,
    }));
    let tx_inner = inner.clone();
    let close_inner = inner.clone();
    let send = move |val: T| {
        let waker = {
            let mut g = tx_inner.lock().unwrap_or_else(|e| e.into_inner());
            g.items.push_back(val);
            g.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    };
    let close = move || {
        let waker = {
            let mut g = close_inner.lock().unwrap_or_else(|e| e.into_inner());
            g.closed = true;
            g.waker.take()
        };
        if let Some(w) = waker {
            w.wake();
        }
    };
    (send, close, AsyncRx(inner))
}

/// Spawns a background update check or download+install job backed by `nsh-updater`.
pub fn spawn_job(package: Option<Package>, automatic: bool) -> AsyncRx<UpdateEvent> {
    let (send, close, rx) = async_channel();
    let res = thread::Builder::new()
        .name("center-dot-update".into())
        .spawn(move || {
            if let Some(pkg) = package {
                match download_verified(&pkg, |pct| {
                    send(UpdateEvent::State(State::Downloading(pct)))
                }) {
                    Ok(bytes) => {
                        if install::install_verified(APP_ID, &bytes).is_ok() {
                            send(UpdateEvent::Installed);
                        } else {
                            send(UpdateEvent::State(State::Failed(Error::Install)));
                        }
                    }
                    Err(e) => send(UpdateEvent::State(State::Failed(e))),
                }
            } else {
                match check() {
                    Ok(st) => send(UpdateEvent::State(st)),
                    Err(e) => send(UpdateEvent::State(if automatic {
                        State::Idle
                    } else {
                        State::Failed(e)
                    })),
                }
            }
            close();
        });
    if res.is_err() {
        let (s2, c2, rx2) = async_channel();
        s2(UpdateEvent::State(State::Failed(Error::Network)));
        c2();
        return rx2;
    }
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest(version: &str, platform: &str, url: &str, sha256: Option<&str>) -> Vec<u8> {
        let mut entry = serde_json::json!({
            "url": url,
            "size": 100_000,
        });
        if let Some(hash) = sha256 {
            entry["sha256"] = serde_json::Value::String(hash.to_owned());
        }
        serde_json::to_vec(&serde_json::json!({
            "id": APP_ID,
            "version": version,
            "platforms": { platform: entry }
        }))
        .unwrap()
    }

    #[test]
    fn config_points_at_github_latest_json_without_api_rate_limit() {
        let cfg = updater_config();
        assert!(cfg.validate().is_ok());
        assert_eq!(
            cfg.manifest_url(),
            "https://github.com/alexticker/center-dot/releases/latest/download/latest.json"
        );
    }

    #[test]
    fn ignores_same_version_and_missing_platform() {
        let cfg = updater_config();
        let hash = nsh_updater::sha256(b"payload");
        let same = sample_manifest(VERSION, "windows-x86_64", "center-dot-x64.exe", Some(&hash));
        assert_eq!(
            check_manifest(&cfg, &same, None, "windows-x86_64"),
            Ok(State::Current)
        );
        let newer = sample_manifest(
            "99.0.0",
            "windows-x86_64",
            "center-dot-x64.exe",
            Some(&hash),
        );
        assert_eq!(
            check_manifest(&cfg, &newer, None, "windows-aarch64"),
            Ok(State::Current)
        );
        let found = check_manifest(&cfg, &newer, None, "windows-x86_64").unwrap();
        assert!(matches!(found, State::Available(pkg) if pkg.display_tag() == "v99.0.0"));
    }

    #[test]
    fn requires_sha256_and_https_urls() {
        let cfg = updater_config();
        let missing_hash = sample_manifest("99.0.0", "windows-x86_64", "center-dot-x64.exe", None);
        assert_eq!(
            check_manifest(&cfg, &missing_hash, None, "windows-x86_64"),
            Err(Error::Checksum)
        );
        let plain_http = sample_manifest(
            "99.0.0",
            "windows-x86_64",
            "http://example.com/center-dot-x64.exe",
            Some(&nsh_updater::sha256(b"x")),
        );
        assert_eq!(
            check_manifest(&cfg, &plain_http, None, "windows-x86_64"),
            Err(Error::Invalid)
        );
    }

    #[test]
    fn download_verifier_rejects_tampering_and_truncation() {
        let data = b"MZ-example-payload";
        let hash = nsh_updater::sha256(data);

        let mut ok = Download::new(&hash, Some(data.len() as u64));
        ok.update(data).unwrap();
        assert!(ok.finish().is_ok());

        let mut tampered = Download::new(&hash, Some(data.len() as u64));
        tampered.update(b"MZ-Example-payload").unwrap();
        assert!(tampered.finish().is_err());

        let mut truncated = Download::new(&hash, Some((data.len() + 1) as u64));
        truncated.update(data).unwrap();
        assert!(truncated.finish().is_err());
    }

    #[test]
    #[ignore = "requires a live connection to GitHub Releases"]
    fn github_live() {
        let result = check();
        println!("nsh-updater GitHub check: {result:?}");
    }
}
