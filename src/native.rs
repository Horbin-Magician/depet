//! Native events run on GPUI's UI thread. Never borrow the GPUI app from a
//! subclass callback: changing capture or moving a window can re-enter it.
use crate::drag::Drag;
use crate::tray::{self, Action, Tray};
use std::{cell::Cell, rc::Rc};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint,
    },
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetCapture, ReleaseCapture, SetCapture, VK_LBUTTON, VK_RBUTTON,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const DRAG_TIMER: usize = 0xd301;

pub struct Native {
    hwnd: HWND,
    drag: Cell<Option<Drag>>,
    pub golden: Cell<bool>,
    tray: Tray,
}

impl Native {
    pub fn install(hwnd: HWND) -> Rc<Self> {
        let state = Rc::new(Self {
            hwnd,
            drag: Cell::new(None),
            golden: Cell::new(true),
            tray: Tray::new(hwnd),
        });
        // The subclass owns one strong reference until WM_NCDESTROY.
        let data = Rc::into_raw(state.clone());
        unsafe {
            if SetWindowSubclass(hwnd, Some(subclass), 1, data as usize) == 0 {
                drop(Rc::from_raw(data));
                panic!("Cannot install the desktop window procedure");
            }
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
        state.tray.register();
        state
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }

    fn set_pass(&self, enabled: bool) {
        // Only add the layered flag for full pass-through. Restore the GPUI
        // composition style even if alpha initialization fails.
        unsafe {
            let original = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let interactive = original & !(WS_EX_LAYERED | WS_EX_TRANSPARENT);
            let style = if enabled {
                interactive | WS_EX_LAYERED | WS_EX_TRANSPARENT
            } else {
                interactive
            };
            if original == style {
                return;
            }
            SetWindowLongW(self.hwnd, GWL_EXSTYLE, style as i32);
            if enabled && SetLayeredWindowAttributes(self.hwnd, 0, 255, LWA_ALPHA) == 0 {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, interactive as i32);
            }
        }
    }

    pub fn center(&self, anchor: POINT) {
        let mut rect = RECT::default();
        unsafe {
            if GetWindowRect(self.hwnd, &mut rect) != 0
                && let Some(area) = work_area(anchor)
            {
                let x = area.left + (area.right - area.left - (rect.right - rect.left)) / 2;
                let y = area.top + (area.bottom - area.top - (rect.bottom - rect.top)) / 2;
                SetWindowPos(
                    self.hwnd,
                    HWND_TOPMOST,
                    x,
                    y,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
        }
    }

    fn act(&self, action: Action) {
        self.cancel();
        unsafe {
            match action {
                Action::ToggleVisibility if self.visible() => {
                    ShowWindow(self.hwnd, SW_HIDE);
                }
                Action::TogglePass => {
                    let pass =
                        GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0;
                    self.set_pass(!pass);
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
                Action::Exit => {
                    self.tray.remove();
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
                Action::Restore | Action::Recall | Action::ToggleVisibility => {
                    self.set_pass(false);
                    if action == Action::Recall {
                        let mut cursor = POINT::default();
                        if GetCursorPos(&mut cursor) != 0 {
                            self.center(cursor);
                        }
                    }
                    ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                }
            }
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.get().is_some_and(|drag| drag.moving)
    }

    fn dpi_scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd).max(96) as f32 / 96. }
    }

    fn begin(&self, lparam: LPARAM) {
        self.cancel();
        let mut rect = RECT::default();
        let mut press = POINT {
            x: lparam as i16 as i32,
            y: (lparam >> 16) as i16 as i32,
        };
        unsafe {
            if ClientToScreen(self.hwnd, &mut press) == 0
                || GetWindowRect(self.hwnd, &mut rect) == 0
            {
                return;
            }
            SetCapture(self.hwnd);
            if GetCapture() != self.hwnd {
                return;
            }
            self.drag.set(Some(Drag::new(
                [press.x, press.y],
                [rect.left, rect.top],
                self.dpi_scale(),
            )));
            // A background window cannot rely on capture outside its visible
            // region. Poll only while pressed to catch fast exits and releases.
            if SetTimer(self.hwnd, DRAG_TIMER, 15, None) == 0 {
                self.cancel();
            }
        }
    }

    fn cancel(&self) {
        if self.drag.take().is_some() {
            unsafe {
                KillTimer(self.hwnd, DRAG_TIMER);
                if GetCapture() == self.hwnd {
                    ReleaseCapture();
                }
            }
        }
    }

    fn update(&self, up: bool) {
        let Some(mut drag) = self.drag.get() else {
            return;
        };
        let mut point = POINT::default();
        unsafe {
            if GetCapture() != self.hwnd || GetCursorPos(&mut point) == 0 {
                self.cancel();
                return;
            }
            let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                VK_LBUTTON
            } else {
                VK_RBUTTON
            };
            let released = up || GetAsyncKeyState(button as i32) >= 0;
            let target = drag.target([point.x, point.y], self.dpi_scale());
            self.drag.set(Some(drag));
            if released {
                self.cancel();
                if !drag.moving {
                    self.golden.set(!self.golden.get());
                }
            }
            if let Some([x, y]) = target {
                let mut rect = RECT::default();
                if GetWindowRect(self.hwnd, &mut rect) == 0 {
                    self.cancel();
                    return;
                }
                let [x, y] = if released {
                    clamp_to_work_area(
                        point,
                        [x, y],
                        [rect.right - rect.left, rect.bottom - rect.top],
                    )
                } else {
                    [x, y]
                };
                if (rect.left, rect.top) != (x, y) {
                    SetWindowPos(
                        self.hwnd,
                        std::ptr::null_mut(),
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
            }
        }
    }

    fn handle(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            // GPUI 0.3 otherwise returns MA_ACTIVATE, overriding WS_EX_NOACTIVATE.
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.begin(lp),
            WM_LBUTTONUP => self.update(true),
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => self.cancel(),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                self.cancel();
                if let Some(action) = self.tray.popup() {
                    self.act(action);
                }
            }
            tray::CALLBACK => {
                if let Some(action) = self.tray.callback(lp) {
                    self.act(action);
                }
            }
            _ if (msg == self.tray.taskbar_created && msg != 0)
                || (msg == WM_TIMER && wp == tray::RETRY_TIMER) =>
            {
                if !self.tray.register() {
                    self.act(Action::Restore);
                }
            }
            WM_TIMER if wp == DRAG_TIMER => self.update(false),
            WM_MOUSEMOVE if self.drag.get().is_some() => self.update(false),
            _ => {
                if msg == WM_DESTROY {
                    self.tray.remove();
                }
                if matches!(msg, WM_CANCELMODE | WM_CAPTURECHANGED | WM_DESTROY)
                    || (msg == WM_SHOWWINDOW && wp == 0)
                    || (msg == WM_WTSSESSION_CHANGE && wp == WTS_SESSION_LOCK as usize)
                    || (msg == WM_POWERBROADCAST && wp == PBT_APMSUSPEND as usize)
                {
                    self.cancel();
                }
                return None;
            }
        }
        Some(0)
    }
}

fn work_area(cursor: POINT) -> Option<RECT> {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    unsafe {
        let monitor = MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST);
        (GetMonitorInfoW(monitor, &mut info) != 0).then_some(info.rcWork)
    }
}

fn clamp_to_work_area(cursor: POINT, origin: [i32; 2], size: [i32; 2]) -> [i32; 2] {
    let Some(area) = work_area(cursor) else {
        return origin;
    };
    [
        origin[0].clamp(area.left, (area.right - size[0]).max(area.left)),
        origin[1].clamp(area.top, (area.bottom - size[1]).max(area.top)),
    ]
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // Keep the state alive across re-entrant calls, including window destruction.
    let ptr = data as *const Native;
    unsafe {
        Rc::increment_strong_count(ptr);
        let state = Rc::from_raw(ptr);
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(subclass), id);
            WTSUnRegisterSessionNotification(hwnd);
            drop(Rc::from_raw(ptr));
        }
        state
            .handle(msg, wp, lp)
            .unwrap_or_else(|| DefSubclassProc(hwnd, msg, wp, lp))
    }
}
