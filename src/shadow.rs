//! A small, always click-through contact shadow. Keeping it off the pet's
//! surface lets the alpha-derived hit region contain only the actual model.
use crate::screen::Placement;
use depet::model::{FOOT, SIDE};
use std::{cell::Cell, ptr};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    w,
};

#[derive(Clone, Copy, PartialEq)]
struct Patch {
    width: i32,
    height: i32,
    alpha: u8,
}
#[derive(Clone, Copy, PartialEq)]
struct State {
    patch: Patch,
    x: i32,
    y: i32,
    topmost: bool,
}

pub struct Shadow {
    hwnd: HWND,
    state: Cell<Option<State>>,
}

impl Shadow {
    pub fn new() -> Option<Self> {
        // A built-in static class avoids a second application event handler.
        // This window has no controls, owner, taskbar entry or keyboard input.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                ptr::null(),
                WS_POPUP | WS_DISABLED,
                0,
                0,
                1,
                1,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null(),
            )
        };
        (!hwnd.is_null()).then(|| Self {
            hwnd,
            state: Cell::default(),
        })
    }

    pub fn hide(&self) {
        if self.state.take().is_some() {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn follow(&self, pet: HWND, p: Placement, bottom: i32, opacity: u8, topmost: bool) {
        let scale = p.side as f32 / SIDE;
        let altitude = ((bottom - p.y) as f32 / scale - FOOT).max(0.);
        let distance = (altitude / 160.).min(1.);
        let alpha = ((1. - distance).powi(2) * opacity as f32 * 2.55).round() as u8;
        if alpha < 4 || p.side <= 0 {
            self.hide();
            return;
        }
        let width = (p.side as f32 * (0.78 - distance * 0.17)).round() as i32;
        let height = (p.side as f32 * 0.14).round().max(2.) as i32;
        let patch = Patch {
            width,
            height,
            alpha,
        };
        let pos = State {
            x: p.x + (p.side - width) / 2 + (scale * 3.).round() as i32,
            y: bottom - height,
            topmost,
            patch,
        };
        let old = self.state.get();
        if old == Some(pos) {
            return;
        }
        if old.is_none_or(|s| s.patch != patch) && !self.paint(pos) {
            self.hide();
            return;
        }
        // Place it directly *behind* the pet, even when the pet is topmost.
        // We never raise the pet or activate either window here.
        unsafe {
            if SetWindowPos(
                self.hwnd,
                pet,
                pos.x,
                pos.y,
                0,
                0,
                SWP_NOACTIVATE | SWP_NOSIZE | SWP_SHOWWINDOW,
            ) != 0
            {
                self.state.set(Some(pos));
            }
        }
    }

    fn paint(&self, state: State) -> bool {
        let Patch {
            width,
            height,
            alpha,
        } = state.patch;
        let header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return false;
            }
            let mut pixels = ptr::null_mut();
            let bmp =
                CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut pixels, ptr::null_mut(), 0);
            if bmp.is_null() {
                DeleteDC(dc);
                return false;
            }
            // Width is in physical pixels. A 32-bit top-down DIB has no
            // padding and expects premultiplied components.
            let output =
                std::slice::from_raw_parts_mut(pixels.cast::<u32>(), (width * height) as usize);
            for y in 0..height {
                let dy = (y as f32 + 0.5) * 2. / height as f32 - 1.;
                for x in 0..width {
                    let dx = (x as f32 + 0.5) * 2. / width as f32 - 1.;
                    let d = dx * dx + dy * dy;
                    let a = ((1. - d).max(0.).powi(2) * 53. + (1. - d * 2.5).max(0.).powi(2) * 25.)
                        .round() as u32;
                    output[(y * width + x) as usize] =
                        (a << 24) | ((a / 13) << 16) | ((a / 14) << 8) | (a / 6);
                }
            }
            let old = SelectObject(dc, bmp);
            let ok = UpdateLayeredWindow(
                self.hwnd,
                ptr::null_mut(),
                &POINT {
                    x: state.x,
                    y: state.y,
                },
                &SIZE {
                    cx: width,
                    cy: height,
                },
                dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            );
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ok != 0
        }
    }
}

impl Drop for Shadow {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
