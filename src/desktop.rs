use crate::native::Native;
use crate::{
    graphics::{Graphics, Sprite},
    mask::Mask,
};
use depet::{model::SIDE, rig::Rig};
use gpui::{Bounds, Corners, IntoElement, RenderImage, Styled, Window, canvas, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{rc::Rc, sync::Arc};
use windows_sys::Win32::{
    Foundation::{HWND, POINT},
    Graphics::Gdi::{DeleteObject, SetWindowRgn},
    UI::WindowsAndMessaging::*,
};

pub struct Desktop {
    hwnd: HWND,
    pub native: Rc<Native>,
    clip: bool,
    mask: Option<Mask>,
    pub graphics: Graphics,
    image: Option<Arc<RenderImage>>,
}

fn handle(window: &gpui::Window) -> HWND {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).unwrap().as_raw()
    else {
        panic!("Windows required")
    };
    handle.hwnd.get() as HWND
}

// A hidden launch (e.g. a login launcher) can also hide the first normal
// window. Only the explicitly requested preferences are allowed to activate.
pub fn show_preferences(window: &gpui::Window) {
    let hwnd = handle(window);
    unsafe {
        ShowWindowAsync(
            hwnd,
            if IsIconic(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_SHOW
            },
        );
    }
}

impl Desktop {
    pub fn new(
        window: &gpui::Window,
        clip: bool,
        initial: Option<crate::screen::Placement>,
        settings: depet::config::Settings,
        prop: bool,
        passive: bool,
        graphics: Graphics,
    ) -> Self {
        let hwnd = handle(window);
        let z = if passive {
            HWND_BOTTOM
        } else if settings.topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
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
                    z,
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
            native: Native::install(hwnd, settings, initial.is_none(), prop, passive),
            hwnd,
            clip,
            mask: None,
            graphics,
            image: None,
        };
        if let Some(placement) = initial {
            desktop.native.place_now(placement);
        } else {
            desktop.native.center(POINT::default());
        }
        if prop {
            return desktop;
        }
        let side = desktop.side(window);
        desktop.update_image(Sprite::Kitten(&Rig::default(), 0.), side);
        // Register the recovery entry and establish the region before showing.
        unsafe {
            SetWindowPos(
                hwnd,
                z,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
        }
        desktop
    }

    fn side(&self, window: &Window) -> u32 {
        self.native.position().map_or_else(
            || (window.viewport_size().width.as_f32() * window.scale_factor()).round() as u32,
            |p| p.side.max(1) as u32,
        )
    }

    fn update_image(&mut self, sprite: Sprite<'_>, side: u32) {
        const ERROR: &str = "3D 绘制失败，正在尝试恢复";
        let Ok(frame) = self.graphics.paint(sprite, side) else {
            self.native.issue.set(Some(ERROR));
            return;
        };
        let image = frame.image;
        if self.native.issue.get() == Some(ERROR) {
            self.native.issue.set(None);
        }
        if self.clip {
            let bgra = image.as_bytes(0).unwrap();
            let effects = matches!(sprite, Sprite::Kitten(..))
                && self
                    .native
                    .present_shadow(bgra, frame.below.as_deref(), side as i32);
            let mask = Mask::from_bgra(bgra, side as usize, effects);
            if self.mask.as_ref() != Some(&mask) {
                let next = mask.region();
                // SetWindowRgn transfers ownership only on success. Keep the
                // previous picture together with its old region on failure.
                if next.is_null() {
                    return;
                }
                unsafe {
                    if SetWindowRgn(self.hwnd, next, 0) == 0 {
                        DeleteObject(next);
                        return;
                    }
                }
                self.mask = Some(mask);
            }
        }
        self.image = Some(image);
    }

    pub fn render(&mut self, sprite: Sprite<'_>, window: &mut Window) -> impl IntoElement + use<> {
        let side = self.side(window);
        let previous = self.image.clone();
        self.update_image(sprite, side);
        if let Some(old) = previous
            && self.image.as_ref().is_none_or(|img| img.id != old.id)
        {
            let _ = window.drop_image(old);
        }
        let image = self.image.clone();
        let length = px(side as f32 / window.scale_factor());
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if let Some(image) = image {
                    let bounds = Bounds::new(bounds.origin, size(length, length));
                    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                }
            },
        )
        .size_full()
    }
}
