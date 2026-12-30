//! Private, short-lived input state. The only retained mouse sample is the
//! previous in-bounds position needed for velocity and gesture detection.
use crate::behavior::Action;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Zone {
    #[default]
    Head,
    Chin,
    Ear,
    Nose,
    Back,
    Belly,
    Paw,
    Tail,
    Yarn,
}

#[derive(Default)]
pub struct Pointer {
    last: Option<[f32; 2]>,
    pub speed: f32,
    pub velocity: [f32; 2],
    pub distance: f32,
    pub closing: bool,
    hover: f32,
    cooldown: f32,
    approached: bool,
}

impl Pointer {
    pub fn observe(&mut self, dt: f32, point: Option<[f32; 2]>, face: [f32; 2]) {
        self.cooldown = (self.cooldown - dt).max(0.);
        self.velocity = [0.; 2];
        self.speed = 0.;
        self.closing = false;
        if let Some([x, y]) = point {
            self.distance = (x - face[0]).hypot(y - face[1]);
            if let Some([px, py]) = self.last
                && (0.001..=0.5).contains(&dt)
            {
                self.velocity = [(x - px) / dt, (y - py) / dt];
                self.speed = self.velocity[0].hypot(self.velocity[1]);
                self.closing = (px - face[0]).hypot(py - face[1]) - self.distance > 5.;
                if self.speed > 18. && self.distance < 125. {
                    self.approached = true;
                }
            }
        } else {
            self.distance = f32::INFINITY;
        }
        self.last = point;
        if self.distance > 125. {
            self.approached = false;
        }
        if self.distance < 68. && self.speed < 50. && self.approached {
            self.hover += dt;
        } else {
            self.hover = 0.;
        }
    }

    pub fn respond(&mut self, trust: f32) -> Option<Action> {
        if self.cooldown > 0. || !self.approached {
            return None;
        }
        let action = if self.speed > 1250. && self.distance < 56. {
            Action::Flinch
        } else if self.hover >= 1.4 {
            if self.distance < 36. && trust >= 0.30 {
                Action::Nuzzle
            } else {
                Action::Reach
            }
        } else {
            return None;
        };
        self.approached = false;
        self.cooldown = 9.;
        Some(action)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn motion_requires_an_approach_and_throttles_reactions() {
        let mut p = Pointer::default();
        let face = [0.; 2];
        for _ in 0..200 {
            p.observe(0.1, Some([15., 0.]), face);
            assert_eq!(p.respond(0.8), None);
        }
        p.observe(0.1, Some([24., 0.]), face);
        for _ in 0..16 {
            p.observe(0.1, Some([24., 0.]), face);
        }
        assert_eq!(p.respond(0.8), Some(Action::Nuzzle));
        p.observe(0.02, Some([-25., 0.]), face);
        assert_eq!(p.respond(0.8), None);
        for _ in 0..100 {
            p.observe(0.1, None, face);
        }
        p.observe(0.02, Some([-65., 0.]), face);
        p.observe(0.02, Some([0., 0.]), face);
        assert_eq!(p.respond(0.8), Some(Action::Flinch));
    }
}
