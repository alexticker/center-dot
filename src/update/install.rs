use std::{
    fs, io,
    io::Write,
    path::{Path, PathBuf},
    process, thread,
    time::Duration,
};

fn staging(exe: &Path, id: u32) -> PathBuf {
    exe.with_file_name(format!(".center-dot-update-{id}"))
}

// The staging directory and the executable are on the same volume. Never reuse an
// existing directory and keep the backup intact if a rollback itself fails.
fn swap(exe: &Path, bytes: &[u8], start: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let dir = staging(exe, process::id());
    fs::create_dir(&dir)?;
    let next = dir.join("next.exe");
    let old = dir.join("previous.exe");
    let result = (|| {
        let mut file = fs::File::create_new(&next)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(exe, &old)?;
        if let Err(error) = fs::rename(&next, exe) {
            fs::rename(&old, exe)?;
            return Err(error);
        }
        if let Err(error) = start(exe) {
            fs::rename(exe, &next)?;
            fs::rename(&old, exe)?;
            return Err(error);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&next);
        let _ = fs::remove_dir(dir);
    }
    result
}

pub(super) fn replace(bytes: &[u8]) -> io::Result<()> {
    let exe = std::env::current_exe()?;
    swap(&exe, bytes, |path| {
        process::Command::new(path)
            .arg("--updated")
            .arg(process::id().to_string())
            .spawn()?;
        Ok(())
    })
}

pub fn clean_previous(id: u32) {
    if let Ok(exe) = std::env::current_exe() {
        let dir = staging(&exe, id);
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
    fn rollback_on_failed_relaunch() {
        let tmp = std::env::temp_dir().join(format!("center-dot-rollback-{}", process::id()));
        fs::create_dir(&tmp).unwrap();
        let exe = tmp.join("test.exe");
        fs::write(&exe, b"original").unwrap();
        let result = swap(&exe, b"replacement", |p| {
            assert_eq!(fs::read(p).unwrap(), b"replacement");
            Err(io::Error::other("simulated failure"))
        });
        assert!(result.is_err());
        assert_eq!(fs::read(&exe).unwrap(), b"original");
        fs::remove_file(&exe).unwrap();
        fs::remove_dir(tmp).unwrap();
    }
}
