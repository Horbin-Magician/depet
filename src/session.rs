//! One process per user session and settings directory. Auto-reset events
//! remember requests even if GPUI has not yet created its first HWND.
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
};

struct Signal(HANDLE);
impl Signal {
    fn open(id: u64, action: &str) -> (Self, bool) {
        let name: Vec<_> = format!(r"Local\DePet.{action}.{id:016X}")
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            let handle = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            let exists = !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS;
            (Self(handle), exists)
        }
    }

    fn notify(&self) {
        if !self.0.is_null() {
            unsafe {
                SetEvent(self.0);
            }
        }
    }

    fn take(&self) -> bool {
        !self.0.is_null() && unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Signal {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

pub struct Session {
    restore: Signal,
    preferences: Signal,
}

impl Session {
    pub fn start(dir: &Path, settings: bool) -> Option<Self> {
        let mut hasher = DefaultHasher::new();
        let path = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        path.components()
            .collect::<PathBuf>()
            .to_string_lossy()
            .to_lowercase()
            .hash(&mut hasher);
        let id = hasher.finish();
        // Open the secondary event before electing the owner, so that the
        // owner already has both handles when a duplicate signals it.
        let (preferences, _) = Signal::open(id, "Preferences");
        let (restore, exists) = Signal::open(id, "Restore");
        if exists {
            if settings && !preferences.0.is_null() {
                preferences.notify();
            } else {
                restore.notify();
            }
            return None;
        }
        Some(Self {
            restore,
            preferences,
        })
    }
    pub fn requested(&self) -> bool {
        self.restore.take()
    }
    pub fn settings_requested(&self) -> bool {
        self.preferences.take()
    }
}

#[test]
fn duplicate_signals_then_exits() {
    let dir = std::env::temp_dir().join(format!("depet-test-{}", rand::random::<u64>()));
    let first = Session::start(&dir, false).unwrap();
    assert!(!first.requested());
    assert!(Session::start(&dir, false).is_none());
    assert!(first.requested());
    assert!(!first.requested());
    assert!(Session::start(&dir.join("."), true).is_none());
    assert!(first.settings_requested());
    assert!(!first.requested());
    drop(first);
    assert!(Session::start(&dir, false).is_some());
}
