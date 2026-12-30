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
    #[cfg(test)]
    pub fn from_test(pixels: &[u8], side: usize) -> Self {
        let mut result = Self::default();
        result.update(pixels, side, true, [0, 0, side, side]);
        result
    }

    pub fn update(
        &mut self,
        bgra: &[u8],
        side: usize,
        separate_effects: bool,
        [x0, y0, x1, y1]: [usize; 4],
    ) {
        let visible = |p: &[u8; 4]| p[3] != 0 && !(separate_effects && crate::shadow::effect(p));
        assert!(side > 0 && side <= 4096 && bgra.len() == side * side * 4);
        let data = &mut self.data;
        data.clear();
        data.reserve(2 + side * 2);
        data.extend_from_slice(&[[0; 4]; 2]);
        let [mut left, mut top, mut right, mut bottom] = [side, side, 0, 0];
        let pixels = bgra.as_chunks::<4>().0;
        let mut last_band = 2;
        for y in y0..y1 {
            let current = data.len();
            let row = &pixels[y * side..y * side + x1];
            let mut x = x0;
            while x < x1 {
                while x < x1 && !visible(&row[x]) {
                    x += 1;
                }
                if x == x1 {
                    break;
                }
                let start = x;
                while x < x1 && visible(&row[x]) {
                    x += 1;
                }
                data.push([start as i32, y as i32, x as i32, y as i32 + 1]);
                left = left.min(start);
                right = right.max(x);
                top = top.min(y);
                bottom = y + 1;
            }
            // A Win32 region is a sequence of non-overlapping horizontal
            // bands. Extend a band only if every span in both rows matches,
            // preserving holes and the required left-to-right ordering.
            let count = data.len() - current;
            if count > 0
                && current - last_band == count
                && data[last_band..current]
                    .iter()
                    .zip(&data[current..])
                    .all(|(a, b)| a[0] == b[0] && a[2] == b[2])
            {
                for rect in &mut data[last_band..current] {
                    rect[3] = y as i32 + 1;
                }
                data.truncate(current);
            } else {
                last_band = current;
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
    fn repeated_spans_merge_without_bridging_horizontal_or_vertical_gaps() {
        let mut pixels = [0u8; 8 * 8 * 4];
        for y in [1, 2, 3, 5, 6] {
            for x in [1, 2, 5, 6] {
                pixels[(y * 8 + x) * 4 + 3] = 255;
            }
        }
        let mut mask = Mask::default();
        mask.update(&pixels, 8, false, [1, 1, 7, 7]);
        assert_eq!(
            &mask.data[2..],
            &[[1, 1, 3, 4], [5, 1, 7, 4], [1, 5, 3, 7], [5, 5, 7, 7]]
        );
        let region = mask.region();
        assert!(!region.is_null());
        for i in 0..64 {
            assert_eq!(
                unsafe { PtInRegion(region, i % 8, i / 8) } != 0,
                pixels[i as usize * 4 + 3] != 0
            );
        }
        unsafe {
            DeleteObject(region);
        }
    }
    #[test]
    fn holes_partial_coverage_and_last_pixel() {
        let mut pixels = vec![0; 4 * 4 * 4];
        for i in [0, 1, 3, 7, 9, 10, 15] {
            pixels[i * 4 + 3] = 64;
        }
        let mut mask = Mask::default();
        mask.update(&pixels, 4, false, [0, 0, 4, 4]);
        let region = mask.region();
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
    fn projected_paws_track_the_floor_and_hang_below_a_ledge() {
        use depet::behavior::Action::*;
        let mut gpu = Renderer::software().unwrap();
        let mut buffer = SurfaceBuffer::default();
        let mut model = Model::default();
        for (action, heading) in [
            (Watch, -2.35),
            (Sit, -2.35),
            (Loaf, -2.35),
            (Walk, 0.),
            (Run, 0.),
            (Bat, 0.),
            (Drape, -1.38),
        ] {
            let mut extent = [180f32, 0.];
            for i in 0..16 {
                model.kitten(&Rig::still(action, 0.31 + i as f32 * 0.12, heading), 0.);
                let bgra = gpu.draw(&mut buffer, &model, 360).unwrap();
                let mask = Mask::from_test(&bgra, 360);
                let bottom = mask.data[1][3] as f32 / 2.;
                extent[0] = extent[0].min(bottom);
                extent[1] = extent[1].max(bottom);
            }
            let foot = depet::model::FOOT;
            let [low, high] = extent;
            match action {
                Drape => assert!(low >= foot + 8. && high < foot + 20.),
                Run => assert!(low >= foot - 9. && high >= foot - 4. && high <= foot + 1.),
                _ => assert!(
                    low >= foot - 4. && high <= foot + 1.,
                    "{action:?} bottom {extent:?}"
                ),
            }
        }
    }

    #[test]
    fn westie_ruff_and_feet_stay_above_the_work_area_edge() {
        use depet::{
            behavior::{Action, Retrieve, Trick},
            config::Appearance,
            model::FOOT,
        };
        let mut gpu = Renderer::software().unwrap();
        let mut buffer = SurfaceBuffer::default();
        let mut model = Model::default();
        for action in [
            Action::Sleep,
            Action::Loaf,
            Action::Belly,
            Action::Drape,
            Action::Roll,
        ]
        .into_iter()
        .chain(Trick::ALL.map(Action::Dog))
        .chain([Retrieve::PickUp, Retrieve::Carry, Retrieve::Give].map(Action::Fetch))
        {
            for i in 0..8 {
                let t = 0.17 + i as f32 * 0.21;
                let heading = if action == Action::Drape {
                    -1.38
                } else {
                    -2.48
                };
                let rig = Rig::still(action, t, heading).with_appearance(Appearance::Westie);
                let orbit = if action == Action::Drape {
                    0.
                } else {
                    i as f32 * 0.8
                };
                model.kitten(&rig, orbit);
                let bgra = gpu.draw(&mut buffer, &model, 180).unwrap();
                let mask = Mask::from_test(&bgra, 180);
                let bottom = mask.data[1][3] as f32;
                if action == Action::Drape {
                    assert!(bottom > FOOT + 7. && bottom < FOOT + 20.);
                } else {
                    assert!(bottom <= FOOT + 2., "{action:?} at {t}, bottom {bottom}");
                }
            }
        }
    }

    #[test]
    fn d3d_pixels_and_gdi_region_match_after_turn_and_resize() {
        let mut gpu = Renderer::software().unwrap();
        let mut buffer = SurfaceBuffer::default();
        let mut model = Model::default();
        let mut mask = Mask::default();
        for (i, size) in [90, 180, 225, 270, 360].into_iter().enumerate() {
            model.kitten(
                &Rig::still(depet::behavior::Action::Watch, i as f32, -2.3),
                i as f32 * 1.4,
            );
            let bgra = gpu.draw(&mut buffer, &model, size).unwrap();
            mask.update(&bgra, size as usize, false, buffer.bounds());
            let region = mask.region();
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
