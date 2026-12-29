//! Sorted Win32 scanline spans from the very same resolved alpha that GPUI
//! displays. No second skeleton, projection or hand-authored click boxes.
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{ExtCreateRegion, HRGN, RDH_RECTANGLES, RGNDATAHEADER},
};

#[derive(Default, PartialEq)]
pub struct Mask {
    // Two header entries followed by the variable-length RECT buffer.
    data: Vec<[i32; 4]>,
}

impl Mask {
    pub fn from_bgra(bgra: &[u8], side: usize, separate_effects: bool) -> Self {
        let visible = |p: &[u8; 4]| p[3] != 0 && !(separate_effects && crate::shadow::effect(p));
        assert!(side > 0 && side <= 4096 && bgra.len() == side * side * 4);
        let mut data = Vec::with_capacity(2 + side * 2);
        data.extend_from_slice(&[[0; 4]; 2]);
        let [mut left, mut top, mut right, mut bottom] = [side, side, 0, 0];
        for (y, row) in bgra.as_chunks::<4>().0.chunks_exact(side).enumerate() {
            let mut x = 0;
            while x < side {
                while x < side && !visible(&row[x]) {
                    x += 1;
                }
                if x == side {
                    break;
                }
                let start = x;
                while x < side && visible(&row[x]) {
                    x += 1;
                }
                data.push([start as i32, y as i32, x as i32, y as i32 + 1]);
                left = left.min(start);
                right = right.max(x);
                top = top.min(y);
                bottom = y + 1;
            }
        }
        let count = data.len() as i32 - 2;
        data[0] = [
            size_of::<RGNDATAHEADER>() as i32,
            RDH_RECTANGLES as i32,
            count,
            count * size_of::<RECT>() as i32,
        ];
        if count > 0 {
            data[1] = [left as i32, top as i32, right as i32, bottom as i32];
        }
        Self { data }
    }
    pub fn region(&self) -> HRGN {
        const {
            assert!(size_of::<RGNDATAHEADER>() == 32 && size_of::<RECT>() == 16);
            assert!(align_of::<RGNDATAHEADER>() == align_of::<i32>());
        }
        if self.data.len() <= 2 {
            return std::ptr::null_mut();
        }
        // RGNDATAHEADER is eight 32-bit words. ExtCreateRegion copies the
        // sorted, non-overlapping rectangles before returning.
        unsafe {
            ExtCreateRegion(
                std::ptr::null(),
                size_of_val(self.data.as_slice()) as u32,
                self.data.as_ptr().cast(),
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use depet::{
        model::{Model, Renderer, SurfaceBuffer},
        rig::Rig,
    };
    use windows_sys::Win32::Graphics::Gdi::{DeleteObject, PtInRegion};

    #[test]
    fn holes_partial_coverage_and_last_pixel() {
        let mut pixels = vec![0; 4 * 4 * 4];
        for i in [0, 1, 3, 7, 9, 10, 15] {
            pixels[i * 4 + 3] = 64;
        }
        let region = Mask::from_bgra(&pixels, 4, false).region();
        assert!(!region.is_null());
        for i in 0..16 {
            assert_eq!(
                unsafe { PtInRegion(region, i % 4, i / 4) } != 0,
                pixels[i as usize * 4 + 3] != 0
            );
        }
        unsafe {
            DeleteObject(region);
        }
    }
    #[test]
    fn d3d_pixels_and_gdi_region_match_after_turn_and_resize() {
        let mut gpu = Renderer::software().unwrap();
        let mut buffer = SurfaceBuffer::default();
        let mut model = Model::default();
        for (i, size) in [90, 180, 225, 270, 360].into_iter().enumerate() {
            model.kitten(
                &Rig::still(depet::behavior::Action::Watch, i as f32, -2.3),
                i as f32 * 1.4,
            );
            let bgra = gpu.draw(&mut buffer, &model, size).unwrap();
            let region = Mask::from_bgra(&bgra, size as usize, false).region();
            assert!(!region.is_null());
            for (i, p) in bgra.as_chunks::<4>().0.iter().enumerate() {
                let (x, y) = ((i as u32 % size) as i32, (i as u32 / size) as i32);
                assert_eq!(unsafe { PtInRegion(region, x, y) } != 0, p[3] > 0);
            }
            unsafe {
                DeleteObject(region);
            }
        }
    }
}
