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
    let mut text = vec![0u16; 32768];
    let mut bytes = (text.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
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
    if enabled()? == enable {
        return Ok(());
    }
    let command = command()?;
    let code = unsafe {
        if enable {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ,
                command.as_ptr().cast(),
                (command.len() * 2) as u32,
            )
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME)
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
