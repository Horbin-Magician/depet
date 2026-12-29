//! Visible top edges in z-order. Only inspect geometry and window styles.
//! We do not request captions, paths, client pixels or accessibility trees.
use crate::screen::Screen;
use depet::{behavior::Ledge, physics::PET_MARGIN};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, RECT},
    Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute},
    UI::WindowsAndMessaging::*,
};

#[derive(Debug, Clone, Copy)]
struct Frame {
    id: usize,
    bounds: [i32; 4],
    standable: bool,
}

#[cfg(windows)]
unsafe extern "system" fn visit(hwnd: HWND, data: LPARAM) -> i32 {
    // EnumWindows calls synchronously. No borrowed state survives the call.
    unsafe {
        if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 || hwnd == GetShellWindow() {
            return 1;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(hwnd, &mut pid) == 0 || pid == std::process::id() {
            return 1;
        }
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        let style = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        if ex & WS_EX_TRANSPARENT != 0 || style & WS_CHILD != 0 {
            return 1;
        }
        let mut cloaked = 0u32;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED as u32,
            (&raw mut cloaked).cast(),
            size_of::<u32>() as u32,
        ) >= 0
            && cloaked != 0
        {
            return 1;
        }
        let mut rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS as u32,
            (&raw mut rect).cast(),
            size_of::<RECT>() as u32,
        ) < 0
            && GetWindowRect(hwnd, &mut rect) == 0
        {
            return 1;
        }
        if rect.left >= rect.right || rect.top >= rect.bottom {
            return 1;
        }
        let frames = &mut *(data as *mut Vec<Frame>);
        frames.push(Frame {
            id: hwnd as usize,
            bounds: [rect.left, rect.top, rect.right, rect.bottom],
            standable: (style & WS_CAPTION == WS_CAPTION || style & WS_THICKFRAME != 0)
                && ex & (WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW) == 0
                && IsZoomed(hwnd) == 0,
        });
        i32::from(frames.len() < 128)
    }
}

fn project(screen: Screen, frames: &[Frame]) -> Vec<Ledge> {
    let [west, north, east, south] = screen.work;
    let mut ledges = Vec::new();
    let mut free = Vec::new();
    let mut next = Vec::new();
    let pad = (screen.scale * PET_MARGIN).ceil() as i32;
    for (i, frame) in frames.iter().enumerate() {
        let [l, y, r, b] = frame.bounds;
        let room = (screen.scale * 144.).ceil() as i32;
        if !frame.standable
            || y < north.saturating_add(room)
            || y > south.saturating_sub(42)
            || b.saturating_sub(y) < 56
            || r <= west
            || l >= east
        {
            continue;
        }
        free.clear();
        free.push((l.max(west), r.min(east)));
        for above in &frames[..i] {
            let [a, top, b, bottom] = above.bounds;
            if top > y + 2 || bottom <= y - room || b <= l || a >= r {
                continue;
            }
            next.clear();
            for &(left, right) in &free {
                if a > left {
                    next.push((left, right.min(a)));
                }
                if b < right {
                    next.push((left.max(b), right));
                }
            }
            std::mem::swap(&mut free, &mut next);
            if free.is_empty() {
                break;
            }
        }
        for &(a, b) in &free {
            if b - a < 2 * pad + 4 {
                continue;
            }
            let [left, height] = screen.local([a + pad, y]);
            ledges.push(Ledge {
                id: frame.id,
                origin: screen.local([l, y])[0],
                left,
                right: screen.local([b - pad, y])[0],
                y: height,
            });
        }
    }
    ledges
}

#[cfg(windows)]
pub fn visible(screen: Screen) -> Vec<Ledge> {
    let mut frames = Vec::<Frame>::with_capacity(24);
    unsafe {
        EnumWindows(Some(visit), (&raw mut frames) as LPARAM);
    }
    project(screen, &frames)
}

#[cfg(target_os = "macos")]
#[derive(Default, Clone, Copy)]
#[repr(C)]
pub struct MacWindow {
    pub bounds: crate::screen::Rect,
    id: u32,
    pub front: bool,
}

#[cfg(target_os = "macos")]
pub fn windows() -> impl Iterator<Item = MacWindow> {
    unsafe extern "C" {
        fn depet_windows(out: *mut MacWindow, capacity: usize) -> usize;
    }
    let mut windows = [MacWindow::default(); 128];
    let count = unsafe { depet_windows(windows.as_mut_ptr(), windows.len()) };
    windows.into_iter().take(count)
}

#[cfg(target_os = "macos")]
pub fn visible(screen: Screen) -> Vec<Ledge> {
    let frames: Vec<_> = windows()
        .map(|window| {
            let r = window.bounds;
            Frame {
                id: window.id as usize,
                bounds: [r.left, r.top, r.right, r.bottom],
                standable: true,
            }
        })
        .collect();
    project(screen, &frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclude_obscured_and_maximized_and_split_the_remaining_span() {
        let screen = Screen {
            work: [-2400, -100, 0, 1600],
            scale: 2.,
        };
        let f = |id, bounds, standable| Frame {
            id,
            bounds,
            standable,
        };
        let cover = f(1, [-1650, 250, -900, 1120], false);
        let window = f(2, [-2300, 900, -250, 1480], true);
        let back = f(3, [-1460, 940, -920, 1250], true);
        let top = f(4, [-2340, -99, 0, 1600], true);
        let edges = project(screen, &[cover, window, back, top]);
        assert_eq!(edges.len(), 2);
        assert_eq!(
            edges[0],
            Ledge {
                id: 2,
                origin: 50.,
                left: 114.,
                right: 311.,
                y: 350.
            }
        );
        assert_eq!(
            edges[1],
            Ledge {
                id: 2,
                origin: 50.,
                left: 814.,
                right: 1011.,
                y: 350.
            }
        );
        assert!(project(screen, &[f(9, screen.work, false), window]).is_empty());
        let overhang = f(5, [-2300, 390, -250, 830], false);
        assert!(project(screen, &[overhang, window]).is_empty());
        let clear = f(6, [-2300, 190, -250, 610], false);
        assert_eq!(project(screen, &[clear, window]).len(), 1);
        assert_eq!(project(screen, &[window, cover]).len(), 1);
    }
}
