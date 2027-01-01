use std::fs;

const LOCK_PATH: &str = "/tmp/clippy.lock";

#[derive(Debug)]
pub struct ExistingPid(pub u32);

pub struct LockFile {
    path: String,
}

impl LockFile {
    pub fn acquire() -> Result<LockFile, ExistingPid> {
        Self::acquire_at(LOCK_PATH)
    }

    pub fn acquire_at(path: &str) -> Result<LockFile, ExistingPid> {
        if let Ok(contents) = fs::read_to_string(path) {
            if let Ok(pid) = contents.trim().parse::<u32>() {
                if process_alive(pid) {
                    return Err(ExistingPid(pid));
                }
                // stale lock — overwrite below
            }
        }
        let my_pid = std::process::id();
        fs::write(path, my_pid.to_string())
            .unwrap_or_else(|e| eprintln!("clippy: could not write lockfile: {e}"));
        Ok(LockFile {
            path: path.to_string(),
        })
    }

    pub fn release(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Drop for LockFile {
    fn drop(&mut self) {
        self.release();
    }
}

fn process_alive(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
}

/// Returns true only if the process with `pid` is named "clippy".
/// Prevents sending SIGUSR1 to an unrelated process that reused a recycled PID.
pub(crate) fn is_clippy_process(pid: u32) -> bool {
    std::process::Command::new("ps")
        .args(["-p", &pid.to_string(), "-o", "comm="])
        .output()
        .map(|o| {
            let name = String::from_utf8_lossy(&o.stdout);
            name.trim() == "clippy"
        })
        .unwrap_or(false)
}

pub fn send_focus_signal(pid: u32) -> Result<(), ()> {
    if !process_alive(pid) || !is_clippy_process(pid) {
        return Err(());
    }
    let result = unsafe { libc::kill(pid as libc::pid_t, libc::SIGUSR1) };
    if result == 0 { Ok(()) } else { Err(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_acquire_writes_and_release_deletes() {
        let path = "/tmp/clippy_test_lock1.lock";
        let _ = fs::remove_file(path);
        let lock = LockFile::acquire_at(path).expect("should acquire");
        assert!(std::path::Path::new(path).exists());
        lock.release();
        assert!(!std::path::Path::new(path).exists());
    }

    #[test]
    fn test_acquire_returns_existing_pid_when_locked() {
        let path = "/tmp/clippy_test_lock2.lock";
        let _ = fs::remove_file(path);
        let _lock = LockFile::acquire_at(path).expect("first acquire");
        let result = LockFile::acquire_at(path);
        assert!(result.is_err());
    }

    #[test]
    fn test_is_clippy_process_rejects_test_binary() {
        // The test runner process is not named "clippy"
        assert!(!is_clippy_process(std::process::id()));
    }

    #[test]
    fn test_stale_lockfile_overwritten() {
        let path = "/tmp/clippy_test_lock3.lock";
        // Write a PID that definitely doesn't exist
        fs::write(path, "99999999").unwrap();
        let lock = LockFile::acquire_at(path).expect("should overwrite stale lock");
        lock.release();
    }
}
