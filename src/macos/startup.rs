//! macOS manages login items for bundled applications.
unsafe extern "C" {
    fn depet_login_status() -> i32;
    fn depet_login_settings();
    fn depet_login_set(enabled: bool) -> bool;
}

pub fn enabled() -> Result<bool, ()> {
    match unsafe { depet_login_status() } {
        0 => Ok(false),
        1 | 2 => Ok(true),
        _ => Err(()),
    }
}

pub fn set(enable: bool) -> Result<(), ()> {
    unsafe { depet_login_set(enable) }.then_some(()).ok_or(())
}

pub fn open_settings() {
    unsafe { depet_login_settings() };
}

pub fn hint() -> &'static str {
    match unsafe { depet_login_status() } {
        2 => "请在系统设置的登录项中允许 DePet",
        3 => "在系统登录项中添加 DePet.app",
        -1 => "请使用打包后的 DePet.app",
        _ => "登录系统后启动当前程序",
    }
}
