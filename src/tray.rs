//! Shell notification icon and one native menu shared with the pet.
use depet::config::Mode;
use std::{cell::Cell, ptr};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT},
        Graphics::Gdi::{CreateBitmap, DeleteObject},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    w,
};

pub const CALLBACK: u32 = WM_APP + 0x31;
pub const RETRY_TIMER: usize = 0xd302;
const ICON_ID: u32 = 1;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    SetMode(Mode),
    Stroke,
    Sleep,
    Roll,
    Yarn,
    Audio,
    Preferences,
    ToggleVisibility,
    TogglePass,
    Restore,
    Recall,
    Exit,
}

#[derive(Clone, Copy, Default)]
pub struct MenuState {
    pub mode: Mode,
    pub asleep: bool,
    pub yarn: bool,
    pub audio: bool,
}

pub struct Tray {
    info: NOTIFYICONDATAW,
    present: Cell<bool>,
    menu_open: Cell<bool>,
    pub taskbar_created: u32,
    pub state: Cell<Option<MenuState>>,
}

impl Tray {
    pub fn new(hwnd: HWND) -> Self {
        let mut info = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE | NIF_SHOWTIP,
            uCallbackMessage: CALLBACK,
            hIcon: cat_icon(),
            Anonymous: NOTIFYICONDATAW_0 {
                uVersion: NOTIFYICON_VERSION_4,
            },
            ..Default::default()
        };
        for (dst, src) in info
            .szTip
            .iter_mut()
            .zip("DePet · 单击恢复交互，右键打开菜单".encode_utf16())
        {
            *dst = src;
        }
        Self {
            info,
            present: Cell::new(false),
            menu_open: Cell::new(false),
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            state: Cell::new(None),
        }
    }

    // TaskbarCreated can also be broadcast when DPI changes. Try modifying
    // an existing icon if Explorer has not actually dropped the registration.
    pub fn register(&self) -> bool {
        unsafe {
            let registered = !self.info.hIcon.is_null()
                && (Shell_NotifyIconW(NIM_ADD, &self.info) != 0
                    || Shell_NotifyIconW(NIM_MODIFY, &self.info) != 0);
            let ready = registered && Shell_NotifyIconW(NIM_SETVERSION, &self.info) != 0;
            self.present.set(ready);
            if ready {
                KillTimer(self.info.hWnd, RETRY_TIMER);
            } else {
                if registered {
                    Shell_NotifyIconW(NIM_DELETE, &self.info);
                }
                SetTimer(self.info.hWnd, RETRY_TIMER, 5000, None);
            }
            ready
        }
    }

    pub fn remove(&self) {
        if self.present.replace(false) {
            unsafe {
                Shell_NotifyIconW(NIM_DELETE, &self.info);
            }
        }
    }

    pub fn ready(&self) -> bool {
        self.present.get()
    }

    pub fn callback(&self, event: isize) -> Option<Action> {
        if (event as u32 >> 16) != ICON_ID || !self.present.get() {
            return None;
        }
        match event as u32 & 0xffff {
            NIN_SELECT | NIN_KEYSELECT => Some(Action::Restore),
            WM_CONTEXTMENU => self.popup(),
            _ => None,
        }
    }

    pub fn popup(&self) -> Option<Action> {
        if self.menu_open.replace(true) {
            return None;
        }
        let action = self.track();
        self.menu_open.set(false);
        action
    }

    fn track(&self) -> Option<Action> {
        let hwnd = self.info.hWnd;
        let mut cursor = POINT::default();
        unsafe {
            if GetCursorPos(&mut cursor) == 0 {
                return None;
            }
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            let visible = IsWindowVisible(hwnd) != 0;
            let pass = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
            let available = if self.present.get() {
                MF_STRING
            } else {
                MF_GRAYED
            };
            if let Some(state) = self.state.get() {
                let active = if state.mode == Mode::Quiet {
                    MF_GRAYED
                } else {
                    MF_STRING
                };
                AppendMenuW(menu, active, 10, w!("摸摸它(&M)"));
                AppendMenuW(
                    menu,
                    active,
                    11,
                    if state.asleep {
                        w!("叫醒它(&W)")
                    } else {
                        w!("睡一会儿(&W)")
                    },
                );
                AppendMenuW(menu, active, 12, w!("打个滚(&B)"));
                AppendMenuW(
                    menu,
                    active,
                    13,
                    if state.yarn {
                        w!("收起毛线球(&Y)")
                    } else {
                        w!("抛毛线球(&Y)")
                    },
                );
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                let modes = CreatePopupMenu();
                if !modes.is_null() {
                    for (i, mode) in Mode::ALL.into_iter().enumerate() {
                        let label: Vec<_> = mode.label().encode_utf16().chain([0]).collect();
                        let mut flags = if mode == state.mode { MF_CHECKED } else { 0 };
                        if mode == Mode::Quiet {
                            flags |= available;
                        }
                        AppendMenuW(modes, flags, 100 + i, label.as_ptr());
                    }
                    if AppendMenuW(menu, MF_POPUP, modes as usize, w!("活动模式(&A)")) == 0 {
                        DestroyMenu(modes);
                    }
                }
                AppendMenuW(
                    menu,
                    active | if state.audio { MF_CHECKED } else { 0 },
                    14,
                    w!("互动音效(&S)"),
                );
                AppendMenuW(menu, MF_STRING, 15, w!("偏好设置…(&E)"));
                AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            }
            AppendMenuW(
                menu,
                available,
                1,
                if visible {
                    w!("隐藏桌宠(&H)")
                } else {
                    w!("显示桌宠(&H)")
                },
            );
            AppendMenuW(
                menu,
                available,
                2,
                if pass {
                    w!("恢复交互(&P)")
                } else {
                    w!("鼠标穿透(&P)")
                },
            );
            AppendMenuW(menu, MF_STRING, 3, w!("召回到当前屏幕(&R)"));
            AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
            AppendMenuW(menu, MF_STRING, 4, w!("退出 DePet(&X)"));

            // TrackPopupMenu requires a foreground owner for outside-click
            // dismissal. Restore only if the user hasn't switched elsewhere.
            let previous = GetForegroundWindow();
            SetForegroundWindow(hwnd);
            let id = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_WORKAREA,
                cursor.x,
                cursor.y,
                0,
                hwnd,
                ptr::null(),
            );
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            if GetForegroundWindow() == hwnd && previous != hwnd && !previous.is_null() {
                SetForegroundWindow(previous);
            }
            match id {
                1 if self.present.get() => Some(Action::ToggleVisibility),
                2 if self.present.get() => Some(Action::TogglePass),
                3 => Some(Action::Recall),
                4 => Some(Action::Exit),
                10 => Some(Action::Stroke),
                11 => Some(Action::Sleep),
                12 => Some(Action::Roll),
                13 => Some(Action::Yarn),
                14 => Some(Action::Audio),
                15 => Some(Action::Preferences),
                100..=103 => Some(Action::SetMode(Mode::ALL[(id - 100) as usize])),
                _ => None,
            }
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        self.remove();
        unsafe {
            if !self.info.hIcon.is_null() {
                DestroyIcon(self.info.hIcon);
            }
        }
    }
}

// Hand-drawn 16px silhouette with a light keyline for both taskbar themes.
fn cat_icon() -> HICON {
    let rows = [
        b"................",
        b"..WW........WW..",
        b".W##W......W##W.",
        b".W###WWWWWW###W.",
        b".W############W.",
        b".W############W.",
        b"W##############W",
        b"W###YY####YY###W",
        b"W###YY####YY###W",
        b"W###YY####YY###W",
        b"W######PP######W",
        b".W############W.",
        b"..W##########W..",
        b"...WWW####WWW...",
        b"......WWWW......",
        b"................",
    ];
    let pixels: Vec<u32> = rows
        .iter()
        .flat_map(|row| row.iter())
        .map(|c| match c {
            b'W' => 0xfffff8e9,
            b'#' => 0xff232335,
            b'Y' => 0xffffbf42,
            b'P' => 0xfff4a4a1,
            _ => 0,
        })
        .collect();
    // CreateIconIndirect copies both bitmaps. The caller owns only the HICON.
    unsafe {
        let mask = CreateBitmap(16, 16, 1, 1, [0u8; 32].as_ptr().cast());
        let color = CreateBitmap(16, 16, 1, 32, pixels.as_ptr().cast());
        let icon = if mask.is_null() || color.is_null() {
            ptr::null_mut()
        } else {
            CreateIconIndirect(&ICONINFO {
                fIcon: 1,
                hbmMask: mask,
                hbmColor: color,
                ..Default::default()
            })
        };
        if !mask.is_null() {
            DeleteObject(mask);
        }
        if !color.is_null() {
            DeleteObject(color);
        }
        icon
    }
}
