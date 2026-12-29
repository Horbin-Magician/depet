//! The threshold is measured in logical pixels. Positions passed by Win32
//! are signed physical desktop coordinates, including on secondary monitors.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    press: [i32; 2],
    origin: [i32; 2],
    scale: f32,
    pub moving: bool,
}

impl Drag {
    pub fn new(press: [i32; 2], origin: [i32; 2], scale: f32) -> Self {
        Self {
            press,
            origin,
            scale,
            moving: false,
        }
    }

    pub fn target(&mut self, cursor: [i32; 2], scale: f32) -> Option<[i32; 2]> {
        let dx = (cursor[0] - self.press[0]) as f32;
        let dy = (cursor[1] - self.press[1]) as f32;
        self.moving |= dx.hypot(dy) > 4. * self.scale;
        self.moving.then(|| {
            std::array::from_fn(|i| {
                cursor[i]
                    - ((self.press[i] - self.origin[i]) as f32 * scale / self.scale).round() as i32
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slop_is_scaled_and_a_drag_never_reverts_to_a_click() {
        let mut drag = Drag::new([200, 300], [130, 210], 1.5);
        assert_eq!(drag.target([206, 300], 1.5), None);
        assert_eq!(drag.target([205, 305], 1.5), Some([135, 215]));
        assert_eq!(drag.target([200, 300], 1.5), Some([130, 210]));
        assert!(drag.moving);
    }

    #[test]
    fn offset_survives_negative_coordinates_and_scale_changes() {
        let mut drag = Drag::new([40, 60], [-10, -10], 1.);
        assert_eq!(drag.target([-650, 999], 2.), Some([-750, 859]));
        assert_eq!(drag.target([-650, 999], 1.), Some([-700, 929]));
    }
}
