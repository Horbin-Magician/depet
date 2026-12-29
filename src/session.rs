//! One process per user session and settings directory. The named auto-reset
//! event also handles a second launch before GPUI has created the first HWND.
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
    ptr,
};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0},
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
};

pub struct Session(HANDLE);

impl Session {
    pub fn start(dir: &Path) -> Option<Self> {
        let mut hasher = DefaultHasher::new();
        let path = std::path::absolute(dir).unwrap_or_else(|_| dir.to_owned());
        path.to_string_lossy().to_lowercase().hash(&mut hasher);
        let name: Vec<_> = format!(r"Local\DePet.Restore.{:016X}", hasher.finish())
            .encode_utf16()
            .chain([0])
            .collect();
        unsafe {
            let handle = CreateEventW(ptr::null(), 0, 0, name.as_ptr());
            if !handle.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
                SetEvent(handle);
                CloseHandle(handle);
                return None;
            }
            Some(Self(handle))
        }
    }

    pub fn requested(&self) -> bool {
        !self.0.is_null() && unsafe { WaitForSingleObject(self.0, 0) == WAIT_OBJECT_0 }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

#[test]
fn duplicate_signals_then_exits() {
    let dir = std::env::temp_dir().join(format!("depet-test-{}", rand::random::<u64>()));
    let first = Session::start(&dir).unwrap();
    assert!(!first.requested());
    assert!(Session::start(&dir).is_none());
    assert!(first.requested());
    assert!(!first.requested());
    drop(first);
    assert!(Session::start(&dir).is_some());
}
