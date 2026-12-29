//! The threshold is measured in logical pixels. Positions passed by Win32
//! are signed physical desktop coordinates, including on secondary monitors.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    press: [i32; 2],
    pub offset: [f32; 2],
    pub side: i32,
    scale: f32,
    pub moving: bool,
}

impl Drag {
    pub fn new(press: [i32; 2], origin: [i32; 2], side: i32, scale: f32) -> Self {
        Self {
            press,
            offset: std::array::from_fn(|i| (press[i] - origin[i]) as f32 / side.max(1) as f32),
            side,
            scale,
            moving: false,
        }
    }

    pub fn target(&mut self, cursor: [i32; 2], side: i32) -> Option<[i32; 2]> {
        let dx = (cursor[0] - self.press[0]) as f32;
        let dy = (cursor[1] - self.press[1]) as f32;
        self.moving |= dx.hypot(dy) > 4. * self.scale;
        self.moving.then(|| {
            std::array::from_fn(|i| cursor[i] - (self.offset[i] * side as f32).round() as i32)
        })
    }
}

/// Short physical motion history, kept in memory only while grabbing the pet.
#[derive(Default)]
pub struct Trail(std::collections::VecDeque<(std::time::Instant, [i32; 2])>);

impl Trail {
    pub fn add(&mut self, now: std::time::Instant, point: [i32; 2]) {
        while self
            .0
            .front()
            .is_some_and(|(at, _)| now.duration_since(*at).as_millis() > 80)
        {
            self.0.pop_front();
        }
        if self
            .0
            .back()
            .is_some_and(|(at, _)| now.duration_since(*at).as_millis() < 2)
        {
            self.0.pop_back();
        }
        self.0.push_back((now, point));
    }
    pub fn velocity(&self) -> [f32; 2] {
        let (Some((a, start)), Some((b, end))) = (self.0.front(), self.0.back()) else {
            return [0.; 2];
        };
        let dt = b.duration_since(*a).as_secs_f32();
        if dt < 0.008 {
            return [0.; 2];
        }
        [
            (end[0] - start[0]) as f32 / dt,
            (start[1] - end[1]) as f32 / dt,
        ]
    }
}

#[test]
fn trail_expires_and_y_points_up() {
    let mut trail = Trail::default();
    let start = std::time::Instant::now();
    trail.add(start, [0, 0]);
    trail.add(start + std::time::Duration::from_millis(50), [25, -10]);
    assert_eq!(trail.velocity(), [500., 200.]);
    trail.add(start + std::time::Duration::from_millis(151), [25, -10]);
    assert_eq!(trail.velocity(), [0., 0.]);
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slop_is_scaled_and_a_drag_never_reverts_to_a_click() {
        let mut drag = Drag::new([200, 300], [130, 210], 270, 1.5);
        assert_eq!(drag.target([206, 300], 270), None);
        assert_eq!(drag.target([205, 305], 270), Some([135, 215]));
        assert_eq!(drag.target([200, 300], 270), Some([130, 210]));
        assert!(drag.moving);
    }

    #[test]
    fn offset_survives_negative_coordinates_and_scale_changes() {
        let mut drag = Drag::new([40, 60], [-10, -10], 180, 1.);
        assert_eq!(drag.target([-650, 999], 360), Some([-750, 859]));
        assert_eq!(drag.target([-650, 999], 180), Some([-700, 929]));
        assert_eq!(drag.target([-650, 999], 225), Some([-713, 911]));
    }
}
