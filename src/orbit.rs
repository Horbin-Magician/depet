//! Interactive orbit around the three-dimensional model. The angle belongs
//! to this viewing session and never changes the pet's position or physics.
use std::f32::consts::TAU;

#[derive(Clone, Copy, Default)]
pub struct Orbit {
    yaw: f32,
    turn: Option<f32>,
    grab: Option<(i32, f32)>,
}

impl Orbit {
    pub fn turn(&mut self) {
        if self.grab.is_none() && self.turn.is_none() {
            self.turn = Some(0.);
        }
    }
    pub fn angle(self) -> f32 {
        let t = self.turn.unwrap_or_default();
        self.yaw + TAU * t * t * (3. - 2. * t)
    }
    pub fn start_grab(&mut self, x: i32) {
        self.yaw = self.angle().rem_euclid(TAU);
        self.turn = None;
        self.grab = Some((x, self.yaw));
    }
    pub fn grabbed(self) -> bool {
        self.grab.is_some()
    }
    pub fn drag(&mut self, x: i32, side: i32) {
        if let Some((start, yaw)) = self.grab {
            self.yaw = (yaw + TAU * (x - start) as f32 / side.max(1) as f32).rem_euclid(TAU);
        }
    }
    pub fn release(&mut self) {
        self.grab = None;
    }
    pub fn advance(&mut self, dt: f32) -> bool {
        if let Some(t) = self.turn {
            let next = t + dt.min(0.1) / 3.2;
            self.turn = (next < 1.).then_some(next);
        }
        self.grabbed() || self.turn.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn manual_angle_is_scale_independent_and_survives_a_full_turn() {
        for side in [90, 180, 360, 1080] {
            let mut o = Orbit::default();
            o.start_grab(-1076);
            o.drag(-1076 + side / 2, side);
            o.release();
            assert!((o.angle() - TAU * 0.5).abs() < 0.001);
            o.turn();
            for _ in 0..96 {
                assert!(o.advance(1. / 60.));
            }
            assert!((o.angle() - TAU).abs() < 0.001);
            for _ in 0..100 {
                o.advance(1. / 60.);
            }
            assert!(!o.advance(0.));
            assert!((o.angle() - TAU * 0.5).abs() < 0.001);
        }
    }
    #[test]
    fn grabbing_during_auto_turn_keeps_visible_angle() {
        let mut o = Orbit::default();
        o.turn();
        for _ in 0..44 {
            o.advance(0.016);
        }
        let a = o.angle();
        o.start_grab(142);
        assert_eq!(a, o.angle());
        o.release();
        assert!(!o.advance(10.));
        assert_eq!(o.angle(), a);
    }
}
