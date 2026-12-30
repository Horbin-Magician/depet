//! A GPUI transparent NSPanel. Geometry stays in points while the texture and
//! matching click mask follow the display's native backing resolution.
use crate::{
    graphics::{Graphics, Sprite},
    native::{Native, Role},
    screen::Placement,
};
use depet::config::Settings;
use gpui::{Corners, IntoElement, RenderImage, Styled, Window, canvas};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{ffi::c_void, rc::Rc, sync::Arc};

fn view(window: &Window) -> *mut c_void {
    let RawWindowHandle::AppKit(handle) = HasWindowHandle::window_handle(window).unwrap().as_raw()
    else {
        panic!("AppKit window required")
    };
    handle.ns_view.as_ptr()
}

pub fn show_preferences(window: &Window) {
    unsafe extern "C" {
        fn depet_preferences(view: *mut c_void);
    }
    unsafe { depet_preferences(view(window)) };
}

pub struct Desktop {
    pub native: Rc<Native>,
    pub graphics: Graphics,
    image: Option<Arc<RenderImage>>,
    original: Vec<u8>,
    side: u32,
    spin: Option<f32>,
}

impl Desktop {
    pub fn new(
        window: &Window,
        role: Role,
        initial: Placement,
        settings: Settings,
        graphics: Graphics,
    ) -> Self {
        Self {
            native: Native::install(view(window), role, initial, settings),
            graphics,
            image: None,
            original: Vec::new(),
            side: 0,
            spin: None,
        }
    }

    pub fn render(&mut self, sprite: Sprite<'_>, window: &mut Window) -> impl IntoElement + use<> {
        const ERROR: &str = "Metal 绘制失败，正在尝试恢复";
        let side = (window.viewport_size().width.as_f32() * window.scale_factor())
            .round()
            .clamp(1., 4096.) as u32;
        let changed = self.side != side
            || match sprite {
                Sprite::Kitten(rig, yaw) => self.native.presented.get() != Some((*rig, yaw)),
                Sprite::Yarn(spin) => self.spin != Some(spin),
                Sprite::Portrait(..) => true,
            };
        if changed {
            let power = self.native.settings.get().power;
            if let Ok(frame) = self.graphics.paint(sprite, side, &mut self.original, power) {
                let mask = if frame.has_marks {
                    &self.original[..]
                } else {
                    frame.image.as_bytes(0).unwrap()
                };
                self.native.mask(mask, side as usize, frame.bounds);
                self.side = side;
                match sprite {
                    Sprite::Kitten(rig, yaw) => self.native.presented.set(Some((*rig, yaw))),
                    Sprite::Yarn(spin) => self.spin = Some(spin),
                    Sprite::Portrait(..) => {}
                }
                if let Some(old) = self.image.replace(frame.image) {
                    let _ = window.drop_image(old);
                }
                if self.native.issue.get() == Some(ERROR) {
                    self.native.issue.set(None);
                }
            } else {
                self.native.issue.set(Some(ERROR));
            }
        }
        let image = self.image.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if let Some(image) = image {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                }
            },
        )
        .size_full()
    }
}
