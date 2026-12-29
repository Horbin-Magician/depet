//! Optional sign-in startup. Access only our per-user value and never replace
//! an entry that points at a different executable.
use std::{io, os::windows::ffi::OsStrExt, ptr};
use windows_sys::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS},
        System::Registry::*,
    },
    w,
};

const RUN: *const u16 = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: *const u16 = w!("DePet");

fn command() -> io::Result<Vec<u16>> {
    let path = std::env::current_exe()?;
    Ok([34u16]
        .into_iter()
        .chain(path.as_os_str().encode_wide())
        .chain([34, 0])
        .collect())
}

pub fn enabled() -> io::Result<bool> {
    enabled_at(RUN)
}

fn enabled_at(key: *const u16) -> io::Result<bool> {
    let mut text = vec![0u16; 32768];
    let mut bytes = (text.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            NAME,
            RRF_RT_REG_SZ,
            ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    match status {
        ERROR_FILE_NOT_FOUND => Ok(false),
        ERROR_SUCCESS => {
            text.truncate(bytes as usize / 2);
            if text == command()? {
                Ok(true)
            } else {
                Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "Another copy is registered",
                ))
            }
        }
        code => Err(io::Error::from_raw_os_error(code as i32)),
    }
}

// Called exclusively on an explicit click in System preferences.
pub fn set(enable: bool) -> io::Result<()> {
    set_at(RUN, enable)
}

fn set_at(key: *const u16, enable: bool) -> io::Result<()> {
    if enabled_at(key)? == enable {
        return Ok(());
    }
    let command = command()?;
    let code = unsafe {
        if enable {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                NAME,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME)
        }
    };
    if code == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::from_raw_os_error(code as i32))
    }
}

#[test]
fn executable_path_is_quoted_and_terminated() {
    let cmd = command().unwrap();
    assert_eq!(cmd[0], 34);
    assert_eq!(&cmd[cmd.len() - 2..], &[34, 0]);
}

#[test]
fn opt_in_cleanup_and_conflicts_on_a_private_volatile_key() {
    struct Sandbox(Vec<u16>);
    impl Drop for Sandbox {
        fn drop(&mut self) {
            unsafe {
                RegDeleteKeyW(HKEY_CURRENT_USER, self.0.as_ptr());
            }
        }
    }
    // This path is ephemeral and has no Windows autostart semantics.
    let path: Vec<_> = format!(r"Software\DePet-test-{:016x}", rand::random::<u64>())
        .encode_utf16()
        .chain([0])
        .collect();
    let mut handle = ptr::null_mut();
    let mut created = 0;
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            path.as_ptr(),
            0,
            ptr::null(),
            REG_OPTION_VOLATILE,
            KEY_QUERY_VALUE | KEY_SET_VALUE,
            ptr::null(),
            &mut handle,
            &mut created,
        )
    };
    assert_eq!(status, ERROR_SUCCESS);
    unsafe {
        RegCloseKey(handle);
    }
    assert_eq!(created, REG_CREATED_NEW_KEY);
    let sandbox = Sandbox(path);
    let key = sandbox.0.as_ptr();
    assert!(!enabled_at(key).unwrap());
    set_at(key, true).unwrap();
    set_at(key, true).unwrap();
    assert!(enabled_at(key).unwrap());
    set_at(key, false).unwrap();
    assert!(!enabled_at(key).unwrap());

    let foreign: Vec<_> = "Another application".encode_utf16().chain([0]).collect();
    assert_eq!(
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                key,
                NAME,
                REG_SZ,
                foreign.as_ptr().cast(),
                (foreign.len() * 2) as u32,
            )
        },
        ERROR_SUCCESS
    );
    for requested in [false, true] {
        assert_eq!(
            set_at(key, requested).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(
            enabled_at(key).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
    }
    drop(sandbox);
}
