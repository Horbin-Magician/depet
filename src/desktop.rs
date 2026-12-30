use crate::native::{Native, Role, z_order};
use crate::{
    graphics::{Graphics, Sprite},
    mask::Mask,
};
use depet::{config::Power, model::SIDE, rig::Rig};
use gpui::{Bounds, Corners, IntoElement, RenderImage, Styled, Window, canvas, px, size};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{rc::Rc, sync::Arc};
use windows_sys::Win32::{
    Foundation::HWND,
    Graphics::Gdi::{DeleteObject, SetWindowRgn},
    UI::WindowsAndMessaging::*,
};

pub struct Desktop {
    hwnd: HWND,
    pub native: Rc<Native>,
    mask: Mask,
    scratch: Mask,
    marks: Vec<u8>,
    pub graphics: Graphics,
    image: Option<Arc<RenderImage>>,
    frame: Option<FrameKey>,
}

// GPUI can ask for the same pose again on WM_MOVE or an unrelated repaint.
// Reuse the submitted image only while both the pose and its layer placement
// still match. Yarn has no separate shadow and can move without re-rendering.
#[derive(Clone, Copy, PartialEq)]
enum FrameKey {
    Kitten(crate::screen::Placement, u8, bool, Power),
    Yarn(u32, f32),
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

// The window side in physical pixels. The first frame can precede a
// placement, so fall back to the viewport GPUI created.
fn side_of(position: Option<crate::screen::Placement>, window: &Window) -> u32 {
    position.map_or_else(
        || (window.viewport_size().width.as_f32() * window.scale_factor()).round() as u32,
        |p| p.side.max(1) as u32,
    )
}

impl Desktop {
    pub fn new(
        window: &gpui::Window,
        role: Role,
        initial: crate::screen::Placement,
        settings: depet::config::Settings,
        graphics: Graphics,
    ) -> Self {
        let hwnd = handle(window);
        let z = z_order(settings.topmost);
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
            native: Native::install(hwnd, settings, role),
            hwnd,
            mask: Mask::default(),
            scratch: Mask::default(),
            marks: Vec::new(),
            graphics,
            image: None,
            frame: None,
        };
        desktop.native.place_now(initial);
        if role == Role::Yarn {
            return desktop;
        }
        let side = side_of(desktop.native.position(), window);
        desktop.update_image(
            Sprite::Kitten(&Rig::default().with_appearance(settings.appearance), 0.),
            side,
        );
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

    fn update_image(&mut self, sprite: Sprite<'_>, side: u32) {
        const ERROR: &str = "3D 绘制失败，正在尝试恢复";
        let power = self.native.settings.get().power;
        let Ok(frame) = self.graphics.paint(sprite, side, &mut self.marks, power) else {
            self.native.issue.set(Some(ERROR));
            return;
        };
        let image = frame.image;
        if self.native.issue.get() == Some(ERROR) {
            self.native.issue.set(None);
        }
        let bgra = image.as_bytes(0).unwrap();
        let effects = matches!(sprite, Sprite::Kitten(..))
            && self.native.present_shadow(
                bgra,
                frame.has_marks.then_some(self.marks.as_slice()),
                side as i32,
                frame.bounds,
            );
        self.scratch
            .update(bgra, side as usize, effects, frame.bounds);
        if self.mask != self.scratch {
            let next = self.scratch.region();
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
            std::mem::swap(&mut self.mask, &mut self.scratch);
        }
        if let Sprite::Kitten(rig, yaw) = sprite {
            self.native.presented.set(Some((*rig, yaw)));
        }
        self.image = Some(image);
    }

    pub fn render(&mut self, sprite: Sprite<'_>, window: &mut Window) -> impl IntoElement + use<> {
        let position = self.native.position();
        let side = side_of(position, window);
        let (key, same_pose) = match sprite {
            Sprite::Kitten(rig, angle) => (
                position.map(|p| {
                    FrameKey::Kitten(
                        p,
                        self.native.effective_opacity(),
                        self.native.visible(),
                        self.native.settings.get().power,
                    )
                }),
                self.native.presented.get() == Some((*rig, angle)),
            ),
            Sprite::Yarn(spin) => (Some(FrameKey::Yarn(side, spin)), true),
            Sprite::Portrait(..) => (None, false),
        };
        if key.is_none() || key != self.frame || !same_pose {
            let previous = self.image.clone();
            self.update_image(sprite, side);
            if let Some(old) = previous {
                if self.image.as_ref().is_none_or(|img| img.id != old.id) {
                    let _ = window.drop_image(old);
                    self.frame = key;
                }
            } else if self.image.is_some() {
                self.frame = key;
            }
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
