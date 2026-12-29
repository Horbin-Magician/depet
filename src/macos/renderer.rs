//! Metal offscreen renderer. The queue completes each frame before returning
//! to Rust, so the submitted slices never outlive their owners.
use super::{
    Model,
    midnight::{CAPACITY, Prim},
};
use std::{
    ffi::{c_char, c_void},
    io::{Error, Result},
    ptr::NonNull,
};

unsafe extern "C" {
    fn depet_renderer(source: *const c_char, capacity: usize) -> *mut c_void;
    fn depet_release(owned: *mut c_void);
    fn depet_draw(
        renderer: *mut c_void,
        texture: *mut *mut c_void,
        side: u32,
        bounds: *const usize,
        uniforms: *const c_void,
        length: usize,
        bones: *const c_void,
        bytes: usize,
        spin: *const f32,
        pixels: *mut u8,
    ) -> bool;
}

pub struct Renderer(NonNull<c_void>);

#[derive(Default)]
pub struct SurfaceBuffer {
    texture: *mut c_void,
    bounds: [usize; 4],
    side: usize,
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { depet_release(self.0.as_ptr()) }
    }
}

impl Drop for SurfaceBuffer {
    fn drop(&mut self) {
        unsafe { depet_release(self.texture) }
    }
}

impl SurfaceBuffer {
    pub fn bounds(&self) -> [usize; 4] {
        self.bounds
    }
    pub fn straighten(&self, pixels: &mut [u8]) {
        let [l, t, r, b] = self.bounds;
        for y in t..b {
            Renderer::straighten(&mut pixels[4 * (y * self.side + l)..4 * (y * self.side + r)]);
        }
    }
}

impl Renderer {
    pub fn new() -> Result<Self> {
        const SOURCE: &str = concat!(include_str!(concat!(env!("OUT_DIR"), "/depet.metal")), "\0");
        let ptr = unsafe { depet_renderer(SOURCE.as_ptr().cast(), CAPACITY * size_of::<Prim>()) };
        NonNull::new(ptr)
            .map(Self)
            .ok_or_else(|| Error::other("无法初始化 Metal 渲染器"))
    }

    pub fn software() -> Result<Self> {
        Err(Error::new(
            std::io::ErrorKind::Unsupported,
            "WARP 软件渲染仅适用于 Windows",
        ))
    }
    pub fn is_software(&self) -> bool {
        false
    }

    pub fn draw(
        &mut self,
        surface: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
    ) -> Result<Vec<u8>> {
        let mut pixels = self.draw_premultiplied(surface, model, side)?;
        surface.straighten(&mut pixels);
        Ok(pixels)
    }

    pub fn draw_premultiplied(
        &mut self,
        surface: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
    ) -> Result<Vec<u8>> {
        self.draw_desktop(surface, model, side, false)
    }

    pub fn draw_desktop(
        &mut self,
        surface: &mut SurfaceBuffer,
        model: &Model,
        side: u32,
        _conserve_cpu: bool,
    ) -> Result<Vec<u8>> {
        let bones = &model.cat.prims[..];
        if !(1..=4096).contains(&side) || bones.len() > CAPACITY {
            return Err(Error::other("Invalid Metal surface or skeleton"));
        }
        let u = model.cat.for_target(side);
        let n = side as usize;
        let bounds = if bones.is_empty() {
            [0, 0, n, n]
        } else {
            model.cat.bounds(u.view[0], side as i32).map(|v| v as usize)
        };
        let mut pixels = vec![0; n * n * 4];
        let [l, t, r, b] = bounds;
        if l < r && t < b {
            assert!(r <= n && b <= n);
            let ok = unsafe {
                depet_draw(
                    self.0.as_ptr(),
                    &mut surface.texture,
                    side,
                    bounds.as_ptr(),
                    (&raw const u).cast(),
                    size_of_val(&u),
                    bones.as_ptr().cast(),
                    size_of_val(bones),
                    model.spin.to_array().as_ptr(),
                    pixels.as_mut_ptr(),
                )
            };
            if !ok {
                return Err(Error::other("Metal draw failed"));
            }
        }
        surface.side = n;
        surface.bounds = bounds;
        Ok(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{behavior::Action, rig::Rig};

    #[test]
    fn metal_keeps_transparency_and_reuses_surfaces_across_resizes() {
        let mut renderer = Renderer::new().unwrap();
        let mut surface = SurfaceBuffer::default();
        let mut model = Model::default();
        let rig = Rig::still(Action::Watch, 0.3, -2.2);
        model.kitten(&rig, 0.);
        for side in [91, 180, 360, 543, 180] {
            let pixels = renderer.draw(&mut surface, &model, side).unwrap();
            let n = side as usize;
            assert_eq!(pixels.len(), 4 * n * n);
            let [l, t, r, b] = surface.bounds();
            let mut opaque = 0;
            for (i, p) in pixels.as_chunks::<4>().0.iter().enumerate() {
                if !(l..r).contains(&(i % n)) || !(t..b).contains(&(i / n)) {
                    assert_eq!(*p, [0; 4]);
                }
                opaque += usize::from(p[3] == 255);
            }
            assert!(opaque > n * n / 30 && opaque < n * n / 2);
            model.yarn(0.);
            let ball = renderer.draw(&mut surface, &model, side).unwrap();
            let center = 4 * ((n / 2) * n + n / 2);
            assert_eq!(ball[3], 0);
            assert_eq!(ball[center + 3], 255);
            assert!(ball[center + 2] > ball[center]);
            model.yarn(1.);
            assert_ne!(
                &ball[center..center + 16],
                &renderer.draw(&mut surface, &model, side).unwrap()[center..center + 16]
            );
            model.kitten(&rig, 0.);
        }
        for invalid in [0, 4097] {
            assert!(renderer.draw(&mut surface, &model, invalid).is_err());
        }
    }
}
