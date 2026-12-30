//! The threshold is measured in logical pixels. Positions passed by Win32
//! are signed physical desktop coordinates, including on secondary monitors.
use std::{cell::Cell, collections::VecDeque, time::Instant};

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
pub struct Trail(VecDeque<(Instant, [i32; 2])>);

impl Trail {
    pub fn add(&mut self, now: Instant, point: [i32; 2]) {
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

/// What one pointer sample means for the rub gesture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RubState {
    /// Still travelling the same way, or not far enough to count.
    Idle,
    /// The first sample of a new gesture.
    Begun,
    /// Three deliberate direction changes: the pet is being stroked.
    Stroke,
}

/// Petting detected from horizontal pointer travel alone. Both desktop
/// shells share it so a rub feels the same on either platform.
#[derive(Default)]
pub struct Rub(Cell<Option<(Instant, i32, i32, u8)>>);

impl Rub {
    pub fn reset(&self) {
        self.0.set(None);
    }

    /// Report one sample. `reach` is the travel, in the same pixels as `x`,
    /// that counts as a deliberate direction change.
    pub fn observe(&self, now: Instant, x: i32, reach: f32) -> RubState {
        let Some((at, anchor, sign, n)) = self.0.get() else {
            self.0.set(Some((now, x, 0, 0)));
            return RubState::Begun;
        };
        if now.duration_since(at).as_millis() > 750 {
            self.0.set(Some((now, x, 0, 0)));
            return RubState::Begun;
        }
        let travel = x - anchor;
        if travel.unsigned_abs() as f32 <= reach {
            return RubState::Idle;
        }
        let dir = travel.signum();
        let changes = n + u8::from(sign != 0 && sign != dir);
        self.0.set((changes < 3).then_some((now, x, dir, changes)));
        if changes >= 3 {
            RubState::Stroke
        } else {
            RubState::Idle
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn trail_expires_and_y_points_up() {
        let mut trail = Trail::default();
        let start = Instant::now();
        trail.add(start, [0, 0]);
        trail.add(start + Duration::from_millis(50), [25, -10]);
        assert_eq!(trail.velocity(), [500., 200.]);
        trail.add(start + Duration::from_millis(151), [25, -10]);
        assert_eq!(trail.velocity(), [0., 0.]);
    }

    #[test]
    fn three_direction_changes_make_one_stroke_and_idle_time_restarts() {
        let rub = Rub::default();
        let t = Instant::now();
        let at = |ms| t + Duration::from_millis(ms);
        assert_eq!(rub.observe(at(0), 100, 14.), RubState::Begun);
        assert_eq!(rub.observe(at(50), 110, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(100), 120, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(150), 100, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(200), 120, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(250), 100, 14.), RubState::Stroke);
        assert_eq!(rub.observe(at(300), 120, 14.), RubState::Begun);
        assert_eq!(rub.observe(at(1100), 120, 14.), RubState::Begun);
        assert_eq!(rub.observe(at(1150), 200, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(1200), 100, 14.), RubState::Idle);
        assert_eq!(rub.observe(at(1250), 200, 14.), RubState::Idle);
        rub.reset();
        assert_eq!(rub.observe(at(1300), 200, 14.), RubState::Begun);
    }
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
