//! Safe update installation using `nsh-updater` (`Installation`) for packaged directories
//! and atomic single-file replacement + `nsh_core::restart` for standalone portable `.exe` builds.
use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    process, thread,
    time::Duration,
};

const OLD_PREFIX: &str = ".nsh-updater-old-";
const LEGACY_PREFIX: &str = ".center-dot-update-";

fn legacy_staging(exe: &Path, id: u32) -> PathBuf {
    exe.with_file_name(format!("{LEGACY_PREFIX}{id}"))
}

fn packaged_installation(app_id: &str) -> Option<nsh_updater::install::Installation> {
    let exe = std::env::current_exe().ok()?;
    let config_path = exe
        .parent()?
        .join("nsh")
        .join("assets")
        .join(nsh_updater::CONFIG_ASSET);
    let config_bytes = fs::read(config_path).ok()?;
    nsh_updater::install::Installation::current(app_id, &config_bytes)
}

/// Atomically swaps a standalone Windows `.exe` without touching any sibling files in its parent
/// folder (safe even if the user placed `center-dot.exe` directly on Desktop or in Downloads).
fn swap_portable_exe(exe: &Path, bytes: &[u8]) -> io::Result<()> {
    let name = exe
        .file_name()
        .ok_or_else(|| io::Error::other("executable has no file name"))?
        .to_string_lossy();
    let pid = process::id();
    let staged = exe.with_file_name(format!(".nsh-updater-new-{pid}-{name}"));
    let backup = exe.with_file_name(format!("{OLD_PREFIX}{pid}-{name}"));

    let result = (|| {
        let mut file = fs::File::create_new(&staged)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);

        fs::rename(exe, &backup)?;
        if let Err(err) = fs::rename(&staged, exe) {
            let _ = fs::rename(&backup, exe);
            return Err(err);
        }
        // Best-effort immediate removal; Windows keeps the renamed running image locked
        // until exit, so `clean_leftovers()` removes it on the restarted run.
        let _ = fs::remove_file(&backup);
        Ok(())
    })();

    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

/// Installs a verified update payload (either an `nsh-updater` archive for packaged installs
/// or a standalone `.exe` for portable installs) and prepares `nsh_core::restart`.
pub(super) fn install_verified(app_id: &str, bytes: &[u8]) -> Result<(), String> {
    nsh_core::restart::remember_program();

    if let Some(installation) = packaged_installation(app_id)
        && !bytes.starts_with(b"MZ")
    {
        let archive =
            std::env::temp_dir().join(format!("nsh-updater-{}-archive.tmp", process::id()));
        fs::write(&archive, bytes).map_err(|e| e.to_string())?;
        let res = installation.install(&archive).map_err(|e| e.to_string());
        let _ = fs::remove_file(&archive);
        res?;
        return Ok(());
    }

    if !bytes.starts_with(b"MZ") {
        return Err("downloaded update is not a Windows executable".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    swap_portable_exe(&exe, bytes).map_err(|e| e.to_string())
}

/// Removes previous-run `.nsh-updater-old-*` leftovers (and delegates to
/// `nsh_updater::install::Installation::remove_leftovers` when packaged).
pub fn clean_leftovers(app_id: &str) {
    if let Some(installation) = packaged_installation(app_id) {
        installation.remove_leftovers();
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(parent) = exe.parent() else {
        return;
    };
    let Some(exe_name) = exe.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return;
    };
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        if name.starts_with(OLD_PREFIX) && name.ends_with(&exe_name) {
            let path = entry.path();
            for _ in 0..8 {
                if fs::remove_file(&path).is_ok() {
                    break;
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// Cleans legacy pre-`nsh-updater` staging directory when upgrading from v0.3.0 (`--updated <pid>`).
pub fn clean_previous(id: u32) {
    if let Ok(exe) = std::env::current_exe() {
        let dir = legacy_staging(&exe, id);
        if !dir
            .symlink_metadata()
            .is_ok_and(|m| m.is_dir() && !m.is_symlink())
        {
            return;
        }
        let old = dir.join("previous.exe");
        for _ in 0..8 {
            if fs::remove_file(&old).is_ok() {
                let _ = fs::remove_dir(dir);
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn portable_swap_replaces_exe_and_preserves_siblings() {
        let tmp = std::env::temp_dir().join(format!("center-dot-swap-{}", process::id()));
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).unwrap();
        let exe = tmp.join("center-dot.exe");
        let sibling = tmp.join("keep-me.txt");
        fs::write(&exe, b"MZ-old").unwrap();
        fs::write(&sibling, b"untouched").unwrap();

        swap_portable_exe(&exe, b"MZ-new").unwrap();

        assert_eq!(fs::read(&exe).unwrap(), b"MZ-new");
        assert_eq!(fs::read(&sibling).unwrap(), b"untouched");
        let _ = fs::remove_dir_all(&tmp);
    }
}
