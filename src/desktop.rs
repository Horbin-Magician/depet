use crate::geometry::{Frame, Mask, SIDE};
use crate::native::Native;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::rc::Rc;
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{CreatePolyPolygonRgn, DeleteObject, HRGN, SetWindowRgn, WINDING},
    UI::WindowsAndMessaging::*,
};

pub struct Desktop {
    hwnd: HWND,
    pub native: Rc<Native>,
    clip: bool,
    mask: Option<Mask>,
}

fn region(mask: &Mask) -> HRGN {
    let points: Vec<_> = mask.points.iter().map(|&[x, y]| POINT { x, y }).collect();
    // Counts partition the entire array, and both buffers live through the call.
    unsafe {
        CreatePolyPolygonRgn(
            points.as_ptr(),
            mask.counts.as_ptr(),
            mask.counts.len() as i32,
            WINDING,
        )
    }
}

impl Desktop {
    pub fn new(
        window: &gpui::Window,
        clip: bool,
        initial: Option<crate::screen::Placement>,
        settings: depet::config::Settings,
        prop: bool,
    ) -> Self {
        let RawWindowHandle::Win32(handle) =
            HasWindowHandle::window_handle(window).unwrap().as_raw()
        else {
            panic!("Windows required")
        };
        let hwnd = handle.hwnd.get() as HWND;
        // The HWND is borrowed from this GPUI window on its owning UI thread.
        unsafe {
            let side = (SIDE * window.scale_factor()).round() as i32;
            let original = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            SetWindowLongW(
                hwnd,
                GWL_STYLE,
                ((original & !WS_OVERLAPPEDWINDOW) | WS_POPUP) as i32,
            );
            let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
            SetWindowLongW(hwnd, GWL_EXSTYLE, (style | WS_EX_NOACTIVATE) as i32);
            assert_ne!(
                GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
                0
            );
            assert_ne!(
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    side,
                    side,
                    SWP_NOMOVE | SWP_NOACTIVATE | SWP_FRAMECHANGED
                ),
                0
            );
        }
        let mut desktop = Self {
            native: Native::install(hwnd, settings, initial.is_none(), prop),
            hwnd,
            clip,
            mask: None,
        };
        desktop.sync_mask(&Frame::sample(0., true, false), window.scale_factor());
        if let Some(placement) = initial {
            desktop.native.place_now(placement);
        } else {
            desktop.native.center(POINT::default());
        }
        if prop {
            return desktop;
        }
        // Register the recovery entry and establish the region before showing.
        unsafe {
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
        desktop
    }

    pub fn sync_mask(&mut self, frame: &Frame, scale: f32) {
        if !self.clip {
            return;
        }
        let mask = Mask::new(frame, scale);
        if self.mask.as_ref() == Some(&mask) {
            return;
        }
        let next = region(&mask);
        // The OS owns the region only on success. On failure keep the old mask.
        unsafe {
            if !next.is_null() && SetWindowRgn(self.hwnd, next, 0) != 0 {
                self.mask = Some(mask);
            } else {
                eprintln!(
                    "Cannot update window region: {}",
                    std::io::Error::last_os_error()
                );
                if !next.is_null() {
                    DeleteObject(next);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_sys::Win32::Graphics::Gdi::PtInRegion;

    #[test]
    fn solid_center_and_tail_releases_old_pixels() {
        for scale in [1., 1.25, 1.5, 2.] {
            let mut tail = [false; 2];
            for (index, seconds) in [0.78, 2.35].into_iter().enumerate() {
                let hrgn = region(&Mask::new(&Frame::sample(seconds, true, false), scale));
                assert!(!hrgn.is_null());
                let hit = |x: f32, y: f32| unsafe {
                    PtInRegion(hrgn, (x * scale) as i32, (y * scale) as i32) != 0
                };
                assert!(hit(90., 90.) && hit(82., 103.) && hit(67., 145.));
                assert!(!hit(10., 10.) && !hit(82., 30.));
                tail[index] = hit(163., 81.);
                unsafe {
                    DeleteObject(hrgn);
                }
            }
            assert_eq!(tail, [true, false]);
        }
    }
}
