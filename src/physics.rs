//! Positions are relative to one monitor's work area, in unscaled pet units.
//! x is the horizontal center, y the height of the feet above the ground.
/// Midnight's body and curled tail at the default 72% projection.
pub const PET_MARGIN: f32 = 64.;
pub const STEP: f32 = 1. / 120.;
pub(crate) const GRAVITY: f32 = 1800.;
const MAX_SPEED: f32 = 1400.;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct World {
    pub width: f32,
    pub height: f32,
}

impl World {
    pub fn limit(self, x: f32, margin: f32) -> f32 {
        let m = margin.min(self.width * 0.5);
        x.clamp(m, self.width - m)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    bounces: u8,
}

impl Body {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x,
            y,
            ..Self::default()
        }
    }

    pub fn launch(&mut self, velocity: [f32; 2], bounces: u8) {
        let [x, y] = velocity;
        let ratio = MAX_SPEED / x.hypot(y).max(MAX_SPEED);
        self.vx = x * ratio;
        self.vy = y * ratio;
        self.bounces = bounces;
    }

    pub fn confine(&mut self, world: World, radius: f32, height: f32) {
        self.x = world.limit(self.x, radius);
        self.y = self.y.clamp(0., (world.height - height).max(0.));
    }

    // Integrate at a fixed frequency. Reflect the remainder of a wall crossing
    // and consume a finite rebound budget at the floor.
    pub fn step(&mut self, world: World, ball: bool) -> bool {
        let (radius, height, retention, bounce) = if ball {
            (17., 34., 0.80, 0.56)
        } else {
            (PET_MARGIN, 134., 0.33, 0.16)
        };
        let next = self.x + self.vx * STEP;
        let wall = world.limit(next, radius);
        self.x = wall;
        if next != wall {
            self.vx *= -retention;
            self.x = world.limit(wall + (wall - next) * retention, radius);
        }
        self.y += (self.vy - GRAVITY * STEP * 0.5) * STEP;
        self.vy -= GRAVITY * STEP;
        let ceiling = (world.height - height).max(0.);
        if self.y > ceiling {
            self.y = ceiling;
            self.vy = -self.vy.abs() * 0.2;
        }
        if self.y > 0. {
            return false;
        }
        self.y = 0.;
        if self.bounces > 0 && self.vy < -230. && ceiling > 0. {
            self.vy *= -bounce;
            self.vx *= 0.76;
            self.bounces -= 1;
            return false;
        }
        self.vy = 0.;
        self.vx = if ball { self.vx * 0.968 } else { 0. };
        if self.vx.abs() < 2. {
            self.vx = 0.;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const WORLD: World = World {
        width: 1000.,
        height: 600.,
    };
    #[test]
    fn throw_is_capped_and_bounces_once() {
        let mut b = Body::new(930., 300.);
        b.launch([9999., -1900.], 1);
        assert!(b.vx.hypot(b.vy) <= 1400.1);
        let mut bounces = 0;
        for _ in 0..300 {
            if b.step(WORLD, false) {
                break;
            }
            if b.vy > 0. && b.y == 0. {
                bounces += 1;
            }
            assert!((PET_MARGIN..=WORLD.width - PET_MARGIN).contains(&b.x));
        }
        assert_eq!(bounces, 1);
        assert_eq!((b.y, b.vx, b.vy), (0., 0., 0.));
    }
    #[test]
    fn tiny_display_and_low_speed_do_not_oscillate() {
        let mut b = Body::new(-80., 0.);
        b.launch([-18., -10.], 1);
        assert!(b.step(
            World {
                width: 92.,
                height: 63.
            },
            false
        ));
        assert_eq!(b.x, 46.);
        assert_eq!(b.vy, 0.);
    }
    #[test]
    fn yarn_rolls_to_rest() {
        let mut b = Body::new(215., 170.);
        b.launch([-500., 300.], 4);
        for _ in 0..1200 {
            b.step(WORLD, true);
        }
        assert_eq!((b.y, b.vx, b.vy), (0., 0., 0.));
    }
}
