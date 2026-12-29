//! Present Midnight’s shadow, ambient halo and floating effects in a click-through
//! Windows layer. The shader renders both into the same frame as the body.
use crate::screen::Placement;
use std::{
    cell::{Cell, RefCell},
    ptr,
};
use windows_sys::{
    Win32::{
        Foundation::{HWND, POINT, SIZE},
        Graphics::Gdi::*,
        UI::WindowsAndMessaging::*,
    },
    w,
};

// Midnight's darkest solid colour is #050505. Only the two translucent
// black effects have zero RGB in the composited shader output.
pub fn effect(pixel: &[u8; 4]) -> bool {
    pixel[0] == 0 && pixel[1] == 0 && pixel[2] == 0
}

struct Surface {
    side: i32,
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    pixels: *mut u32,
}

impl Surface {
    fn new(side: i32) -> Option<Self> {
        if !(1..=4096).contains(&side) {
            return None;
        }
        let header = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(ptr::null_mut());
            if dc.is_null() {
                return None;
            }
            let mut pixels = ptr::null_mut();
            let bitmap =
                CreateDIBSection(dc, &header, DIB_RGB_COLORS, &mut pixels, ptr::null_mut(), 0);
            if bitmap.is_null() || pixels.is_null() {
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                DeleteDC(dc);
                return None;
            }
            let old = SelectObject(dc, bitmap);
            if old.is_null() {
                DeleteObject(bitmap);
                DeleteDC(dc);
                return None;
            }
            Some(Self {
                side,
                dc,
                bitmap,
                old,
                pixels: pixels.cast(),
            })
        }
    }

    fn draw(
        &mut self,
        hwnd: HWND,
        at: Placement,
        opacity: u8,
        bgra: &[u8],
        below: Option<&[u8]>,
    ) -> bool {
        let side = self.side;
        if bgra.len() != 4 * (side * side) as usize {
            return false;
        }
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: (u16::from(opacity) * 255 / 100) as u8,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        // A top-down 32-bit section has exactly side*side pixels. Black
        // needs no premultiplication. Clear body pixels to avoid double AA.
        unsafe {
            let dst = std::slice::from_raw_parts_mut(self.pixels, (side * side) as usize);
            if let Some(extra) = below.filter(|bytes| bytes.len() == bgra.len()) {
                bytemuck::cast_slice_mut::<u32, u8>(dst).copy_from_slice(extra);
            } else {
                for (out, pixel) in dst.iter_mut().zip(bgra.as_chunks::<4>().0) {
                    *out = if effect(pixel) {
                        u32::from(pixel[3]) << 24
                    } else {
                        0
                    };
                }
            }
            UpdateLayeredWindow(
                hwnd,
                ptr::null_mut(),
                &POINT { x: at.x, y: at.y },
                &SIZE { cx: side, cy: side },
                self.dc,
                &POINT::default(),
                0,
                &blend,
                ULW_ALPHA,
            ) != 0
        }
    }
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

pub struct Shadow {
    hwnd: HWND,
    shown: Cell<bool>,
    surface: RefCell<Option<Surface>>,
}

impl Shadow {
    pub fn new() -> Option<Self> {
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
            shown: Cell::new(false),
            surface: RefCell::default(),
        })
    }

    pub fn hide(&self) {
        if self.shown.replace(false) {
            unsafe {
                ShowWindow(self.hwnd, SW_HIDE);
            }
        }
    }

    pub fn follow(
        &self,
        pet: HWND,
        at: Placement,
        opacity: u8,
        bgra: &[u8],
        below: Option<&[u8]>,
    ) -> bool {
        let Ok(mut slot) = self.surface.try_borrow_mut() else {
            return self.shown.get();
        };
        if slot.as_ref().is_none_or(|s| s.side != at.side) {
            *slot = Surface::new(at.side);
        }
        let drawn = slot
            .as_mut()
            .is_some_and(|s| s.draw(self.hwnd, at, opacity, bgra, below));
        drop(slot);
        if !drawn {
            self.hide();
            return false;
        }
        unsafe {
            if !self.shown.get() || GetWindow(self.hwnd, GW_HWNDPREV) != pet {
                if SetWindowPos(
                    self.hwnd,
                    pet,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                ) == 0
                {
                    self.hide();
                    return false;
                }
                self.shown.set(true);
            }
        }
        true
    }
}
impl Drop for Shadow {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.hwnd);
        }
    }
}
