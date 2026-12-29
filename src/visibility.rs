//! Fullscreen decisions use only window geometry, process id and shell class.
//! The three independent reasons to hide never undo each other.
use crate::screen::Screen;
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::WindowsAndMessaging::*,
};

const DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Default)]
pub struct Visibility {
    manual: bool,
    locked: bool,
    suspended: bool,
    covered: bool,
    override_cover: bool,
    pending: Option<Instant>,
}

impl Visibility {
    pub fn visible(self) -> bool {
        !(self.manual || self.locked || self.suspended || (self.covered && !self.override_cover))
    }

    pub fn hide(&mut self) {
        self.manual = true;
    }

    pub fn reveal(&mut self) {
        self.manual = false;
        self.override_cover = self.covered || self.pending.is_some();
    }

    pub fn lock(&mut self, active: bool) {
        self.locked = active;
    }

    pub fn suspend(&mut self, active: bool) {
        self.suspended = active;
    }

    pub fn check(&mut self, now: Instant, enabled: bool, covers: bool) {
        if !enabled {
            self.covered = false;
            self.override_cover = false;
            self.pending = None;
        } else if covers == self.covered {
            self.pending = None;
            if !covers {
                self.override_cover = false;
            }
        } else if now.saturating_duration_since(*self.pending.get_or_insert(now)) >= DEBOUNCE {
            self.covered = covers;
            self.pending = None;
            if !covers {
                self.override_cover = false;
            }
        }
    }
}

fn fills(bounds: RECT, monitor: RECT) -> bool {
    bounds.left <= monitor.left + 1
        && bounds.top <= monitor.top + 1
        && bounds.right >= monitor.right - 1
        && bounds.bottom >= monitor.bottom - 1
}

pub fn fullscreen(screen: Screen) -> bool {
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null()
            || front == GetShellWindow()
            || front == GetDesktopWindow()
            || IsWindowVisible(front) == 0
            || IsIconic(front) != 0
        {
            return false;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(front, &mut pid) == 0 || pid == std::process::id() {
            return false;
        }
        if IsZoomed(front) != 0
            && GetWindowLongW(front, GWL_STYLE) as u32 & WS_CAPTION == WS_CAPTION
        {
            return false;
        }
        let mut bounds = RECT::default();
        if GetWindowRect(front, &mut bounds) == 0 {
            return false;
        }
        let [l, t, r, b] = screen.work;
        let center = POINT {
            x: l + (r - l) / 2,
            y: t + (b - t) / 2,
        };
        let monitor = MonitorFromPoint(center, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(monitor, &mut info) == 0 || !fills(bounds, info.rcMonitor) {
            return false;
        }
        let mut class = [0u16; 64];
        let n = GetClassNameW(front, class.as_mut_ptr(), class.len() as i32);
        n > 0
            && ![
                "Progman",
                "WorkerW",
                "Shell_TrayWnd",
                "Shell_SecondaryTrayWnd",
            ]
            .iter()
            .any(|name| name.encode_utf16().eq(class[..n as usize].iter().copied()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fullscreen_is_monitor_specific_and_excludes_the_taskbar_gap() {
        let monitor = RECT {
            left: -1080,
            top: -500,
            right: 0,
            bottom: 1420,
        };
        assert!(fills(monitor, monitor));
        assert!(!fills(
            RECT {
                bottom: 1372,
                ..monitor
            },
            monitor
        ));
        assert!(!fills(
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1080
            },
            monitor
        ));
    }

    #[test]
    fn fullscreen_debounces_both_edges_and_respects_manual_hide() {
        let mut v = Visibility::default();
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        v.check(t, true, true);
        v.check(at(450), true, false);
        v.check(at(500), true, true);
        assert!(v.visible());
        v.check(at(1000), true, true);
        assert!(!v.visible());
        v.check(at(1100), true, false);
        assert!(!v.visible());
        v.check(at(1600), true, false);
        assert!(v.visible());
        v.hide();
        v.check(at(1700), true, true);
        v.check(at(2200), true, true);
        v.check(at(2300), true, false);
        v.check(at(2800), true, false);
        assert!(!v.visible());
        v.reveal();
        assert!(v.visible());
    }

    #[test]
    fn explicit_recall_overrides_only_the_current_fullscreen_session() {
        let mut v = Visibility::default();
        let mut t = Instant::now();
        let advance = |v: &mut Visibility, t: &mut Instant, on| {
            v.check(*t, true, on);
            *t += DEBOUNCE;
            v.check(*t, true, on);
        };
        advance(&mut v, &mut t, true);
        assert!(!v.visible());
        v.reveal();
        advance(&mut v, &mut t, true);
        assert!(v.visible());
        advance(&mut v, &mut t, false);
        advance(&mut v, &mut t, true);
        assert!(!v.visible());
        v.check(t, false, true);
        v.lock(true);
        v.suspend(true);
        v.lock(false);
        assert!(!v.visible());
        v.suspend(false);
        assert!(v.visible());
    }
}
