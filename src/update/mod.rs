//! GitHub Releases. Only an explicit install request can download executable code.
mod http;
mod install;
pub use install::clean_previous;

use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{sync::mpsc, thread};
use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::WM_APP};
use windows_core::w;

pub const MESSAGE: u32 = WM_APP + 6;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ARCH: &str = if cfg!(target_arch = "aarch64") {
    "arm64"
} else {
    "x64"
};
const LIMIT: usize = 32 * 1024 * 1024;
const REPO: &str = "alexticker/center-dot";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Error {
    Network,
    RateLimit,
    Missing,
    Invalid,
    NoAsset,
    Checksum,
    Install,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    pub tag: String,
    asset: String,
    size: usize,
    digest: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Default)]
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

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    prerelease: bool,
    draft: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    size: usize,
    digest: Option<String>,
}

fn parse_release(data: &[u8]) -> Result<State, Error> {
    let release: Release = serde_json::from_slice(data).map_err(|_| Error::Invalid)?;
    let tag = release.tag_name;
    let version =
        Version::parse(tag.strip_prefix('v').unwrap_or(&tag)).map_err(|_| Error::Invalid)?;
    if release.draft
        || release.prerelease
        || !version.pre.is_empty()
        || version
            .cmp_precedence(&Version::parse(VERSION).unwrap())
            .is_le()
    {
        return Ok(State::Current);
    }
    let name = format!("center-dot-{ARCH}.exe");
    let asset = release
        .assets
        .iter()
        .find(|a| a.name == name)
        .ok_or(Error::NoAsset)?;
    if !(65536..=LIMIT).contains(&asset.size) {
        return Err(Error::Invalid);
    }
    let digest = asset
        .digest
        .as_deref()
        .and_then(|s| s.strip_prefix("sha256:"))
        .map(str::to_owned);
    if digest.is_none() && !release.assets.iter().any(|a| a.name == "SHA256SUMS.txt") {
        return Err(Error::Checksum);
    }
    Ok(State::Available(Package {
        tag,
        asset: name,
        size: asset.size,
        digest,
    }))
}

fn check() -> Result<State, Error> {
    let path = format!("/repos/{REPO}/releases/latest");
    match http::get(w!("api.github.com"), &path, 512 * 1024, |_| {}) {
        Ok(body) => parse_release(&body),
        Err(Error::Missing) => Ok(State::Unpublished),
        Err(e) => Err(e),
    }
}

fn checksum(data: &str, name: &str) -> Option<String> {
    data.lines().find_map(|line| {
        let mut cols = line.split_whitespace();
        let hash = cols.next()?;
        let file = cols.next()?.trim_start_matches('*');
        (file == name && hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| hash.to_owned())
    })
}

fn verify(bytes: &[u8], size: usize, expected: &str) -> Result<(), Error> {
    if bytes.len() != size
        || !bytes.starts_with(b"MZ")
        || !format!("{:x}", Sha256::digest(bytes)).eq_ignore_ascii_case(expected)
    {
        return Err(Error::Checksum);
    }
    Ok(())
}

fn download(pkg: Package, mut progress: impl FnMut(u8)) -> Result<Vec<u8>, Error> {
    // Build the HTTPS path ourselves from the validated SemVer tag and the local architecture.
    let base = format!("/{REPO}/releases/download/{}", pkg.tag);
    let digest = match pkg.digest {
        Some(hash) => hash,
        None => {
            let data = http::get(
                w!("github.com"),
                &format!("{base}/SHA256SUMS.txt"),
                65536,
                |_| {},
            )?;
            checksum(&String::from_utf8_lossy(&data), &pkg.asset).ok_or(Error::Checksum)?
        }
    };
    let mut previous = 0;
    let bytes = http::get(
        w!("github.com"),
        &format!("{base}/{}", pkg.asset),
        pkg.size,
        |n| {
            let percent = (n * 100 / pkg.size) as u8;
            if percent != previous {
                progress(percent);
                previous = percent;
            }
        },
    )?;
    verify(&bytes, pkg.size, &digest)?;
    Ok(bytes)
}

enum Event {
    State(State),
    Verified(Vec<u8>),
}
#[derive(Default)]
pub struct Updates {
    pending: Option<mpsc::Receiver<Event>>,
}
impl Updates {
    pub fn start(&mut self, hwnd: HWND, state: &mut State, automatic: bool) {
        if self.pending.is_some() {
            return;
        }
        let package = match state {
            State::Available(pkg) if !automatic => Some(pkg.clone()),
            _ => None,
        };
        *state = if package.is_some() {
            State::Downloading(0)
        } else {
            State::Checking
        };
        let (tx, rx) = mpsc::channel();
        let raw = hwnd.0 as usize;
        let worker = thread::Builder::new()
            .name("center-dot-update".into())
            .spawn(move || {
                let emit = |event| {
                    if tx.send(event).is_ok() {
                        crate::app::notify(HWND(raw as _), MESSAGE, 0)
                    }
                };
                let result = if let Some(pkg) = package {
                    download(pkg, |n| emit(Event::State(State::Downloading(n))))
                        .map(Event::Verified)
                } else {
                    check().map(Event::State)
                };
                emit(result.unwrap_or_else(|e| {
                    Event::State(if automatic {
                        State::Idle
                    } else {
                        State::Failed(e)
                    })
                }));
            });
        if worker.is_ok() {
            self.pending = Some(rx);
        } else {
            *state = State::Failed(Error::Network);
        }
    }
    // A posted message merely wakes the UI. Only this private channel can supply a verified update.
    pub fn receive(&mut self, state: &mut State) -> bool {
        let Some(rx) = &self.pending else {
            return false;
        };
        while let Ok(event) = rx.try_recv() {
            match event {
                Event::State(next) => *state = next,
                Event::Verified(bytes) => {
                    self.pending = None;
                    if install::replace(&bytes).is_ok() {
                        return true;
                    }
                    *state = State::Failed(Error::Install);
                    return false;
                }
            }
            if !matches!(state, State::Downloading(_)) {
                self.pending = None;
                break;
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(tag: &str) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "tag_name":tag,"draft":false,"prerelease":false,
            "assets":[{"name":format!("center-dot-{ARCH}.exe"),"size":100000},
                      {"name":"SHA256SUMS.txt","size":100}]
        }))
        .unwrap()
    }
    #[test]
    fn ignores_prereleases_and_same_version() {
        assert_eq!(parse_release(&sample(VERSION)), Ok(State::Current));
        assert_eq!(parse_release(&sample("v10.0.0-beta.1")), Ok(State::Current));
        assert_eq!(parse_release(&sample("v1.0.1/other")), Err(Error::Invalid));
    }
    #[test]
    fn matching_arch_and_checksums_required() {
        let mut json: serde_json::Value = serde_json::from_slice(&sample("v99.0.0")).unwrap();
        let parse = |j: &serde_json::Value| parse_release(&serde_json::to_vec(j).unwrap());
        assert!(matches!(parse(&json), Ok(State::Available(_))));
        json["assets"].as_array_mut().unwrap().pop();
        assert_eq!(parse(&json), Err(Error::Checksum));
        json["assets"][0]["name"] = "unrelated.exe".into();
        assert_eq!(parse(&json), Err(Error::NoAsset));
    }
    #[test]
    fn rejects_tampered_and_truncated_downloads() {
        let data = b"MZ-example";
        let hash = format!("{:x}", Sha256::digest(data));
        let sums = format!("{}  other.exe\n{hash}  *center-dot-x64.exe", "0".repeat(64));
        assert_eq!(checksum(&sums, "center-dot-x64.exe"), Some(hash.clone()));
        assert_eq!(verify(data, data.len(), &hash), Ok(()));
        assert_eq!(
            verify(b"MZ-Example", data.len(), &hash),
            Err(Error::Checksum)
        );
        assert_eq!(verify(data, data.len() + 1, &hash), Err(Error::Checksum));
    }
    #[test]
    #[ignore = "requires a live connection to the public GitHub API"]
    fn github_live() {
        let result = check().unwrap();
        println!("GitHub: {result:?}");
    }
}
