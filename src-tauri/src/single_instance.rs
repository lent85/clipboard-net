use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Mutex;

pub const LOCK_FILE_NAME: &str = "instance.lock";

/// Returns whether launching an instance with `args` should present the main window.
pub fn should_show_window(args: &[String]) -> bool {
    !args.iter().any(|arg| arg == "--minimized")
}

/// Exclusive OS-level file lock preventing duplicate instances from starting concurrently.
pub struct InstanceLock {
    file: File,
}

impl InstanceLock {
    /// Attempts to acquire an exclusive non-blocking lock on `dir/instance.lock`.
    ///
    /// Returns `Ok(None)` when another active instance already holds the lock.
    pub fn try_acquire(dir: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(dir)?;
        let lock_path = dir.join(LOCK_FILE_NAME);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;

        match fs4::FileExt::try_lock(&file) {
            Ok(()) => Ok(Some(Self { file })),
            Err(fs4::TryLockError::WouldBlock) => Ok(None),
            Err(fs4::TryLockError::Error(err)) => Err(err),
        }
    }
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        // Release the lock without unlinking the file to avoid Unix inode races.
        let _ = fs4::FileExt::unlock(&self.file);
    }
}

/// Managed Tauri state holding the process-wide instance lock until application exit.
pub struct InstanceLockState(Mutex<Option<InstanceLock>>);

impl InstanceLockState {
    pub fn new(lock: Option<InstanceLock>) -> Self {
        Self(Mutex::new(lock))
    }

    pub fn release(&self) {
        let mut guard = self.0.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instance_lock_allows_only_one_holder_at_a_time() {
        let dir = std::env::temp_dir().join(format!("clipnet-lock-test-{}", uuid::Uuid::new_v4()));

        let first = InstanceLock::try_acquire(&dir)
            .expect("first try_acquire should succeed")
            .expect("first instance should acquire lock");

        let second = InstanceLock::try_acquire(&dir).expect("second try_acquire should not error");
        assert!(
            second.is_none(),
            "second instance must not acquire lock while first holds it"
        );

        drop(first);

        let third = InstanceLock::try_acquire(&dir)
            .expect("third try_acquire should succeed")
            .expect("lock should be acquirable after first holder drops");
        drop(third);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_show_window_respects_minimized_flag() {
        assert!(should_show_window(&[]));
        assert!(should_show_window(&["clipboard-net".to_string()]));
        assert!(!should_show_window(&[
            "clipboard-net".to_string(),
            "--minimized".to_string(),
        ]));
    }
}
