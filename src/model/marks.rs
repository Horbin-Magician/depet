//! Screen-space motion accents anchored to the projected dog. GDI+ and
//! Core Graphics trace the same cubic curves, away from the input mask.
use super::Reaction;
use crate::behavior::{Action, Trick};
use std::f32::consts::PI;

// Allow for the spring between a paw's target and its actual contact.
const DIG_CONTACT: f32 = Trick::DIG_START + 0.04;
const SNIFF_START: f32 = 0.37;
const SNIFF_INTERVAL: f32 = 0.39;
const SHAKE_START: f32 = 0.1;
const SHAKE_DURATION: f32 = 0.9;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Stroke {
    pub path: [f32; 8],
    pub alpha: f32,
}

impl Reaction {
    pub(super) fn visible(action: Action, t: f32, facing: bool) -> bool {
        match action {
            Action::Meow
            | Action::Purr
            | Action::Bat
            | Action::Sleep
            | Action::Dog(Trick::Bark | Trick::Wag) => true,
            Action::Dog(Trick::Shake) => (SHAKE_START..SHAKE_START + SHAKE_DURATION).contains(&t),
            Action::Dog(Trick::Dig) => (0.0..5.0).contains(&Self::dig_phase(t)),
            Action::Dog(Trick::Sniff) => {
                facing && (SNIFF_START..SNIFF_START + 3. * SNIFF_INTERVAL).contains(&t)
            }
            _ => false,
        }
    }

    pub(super) fn dig_phase(t: f32) -> f32 {
        (t - DIG_CONTACT) / Trick::DIG_INTERVAL
    }

    pub fn strokes(self) -> Option<[Stroke; 4]> {
        let [x, y] = self.anchor;
        let mut lines = [Stroke::default(); 4];
        match self.action {
            Action::Dog(Trick::Shake) => {
                let k = (self.t - SHAKE_START) / SHAKE_DURATION;
                let pulse = (PI * k).sin() * (0.9 + 0.1 * (self.t * 49.).cos());
                for (i, stroke) in lines.iter_mut().enumerate() {
                    let side = if i < 2 { -1. } else { 1. };
                    let outer = (i % 2) as f32;
                    let a = x + side * (33. + 6. * outer + 2. * pulse);
                    let b = a + 4. * side;
                    let r = 11. - 3. * outer;
                    stroke.path = [a, y - r, b, y - r * 0.45, b, y + r * 0.45, a, y + r];
                    stroke.alpha = (0.85 - 0.24 * outer) * pulse;
                }
            }
            Action::Dog(Trick::Sniff) => {
                // Draw in air beyond the visible side of the nose.
                let dir = x - self.head_x;
                let weight = ((dir.abs() - 5.) / 10.).clamp(0., 1.);
                let k = ((self.t - SNIFF_START) / SNIFF_INTERVAL).fract();
                for (i, line) in lines[..2].iter_mut().enumerate() {
                    let dy = if i == 0 { 1. } else { -1. };
                    let dx = dir.signum() * (15. - k * 5.);
                    let a = y + dy * 2.;
                    let b = y + dy * 6.;
                    line.path = [
                        x + dx,
                        a,
                        x + dx * 1.28,
                        a,
                        x + dx * 1.35,
                        b,
                        x + dx * 1.62,
                        b,
                    ];
                    line.alpha = 0.76 * weight * (PI * k).sin();
                }
            }
            Action::Dog(Trick::Dig) => {
                // Two flecks follow each raking paw, fading at contact.
                let k = Self::dig_phase(self.t).fract();
                let dx = -self.heading.cos();
                for (i, line) in lines[..2].iter_mut().enumerate() {
                    let a = x + dx * (6. + 14. * k);
                    let b = a + dx * (4. + 3. * i as f32);
                    let h = i as f32 * 4.;
                    let rise = y + h + (PI * k).sin() * 3.;
                    line.path = [
                        a,
                        rise,
                        a + dx,
                        rise + 1.,
                        b - dx,
                        rise + 1. + h,
                        b,
                        rise + 1. + h,
                    ];
                    line.alpha = (PI * k).sin() * 0.85 * dx.abs();
                }
            }
            _ => return None,
        }
        Some(lines)
    }
}
