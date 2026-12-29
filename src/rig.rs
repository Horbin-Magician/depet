//! Compact animation rig. The pelvis drives the shoulders, neck, head and paws.
//! Body channels ease independently; strides are tied to ground distance.
use crate::behavior::{Action, Pet};
use std::f32::consts::{PI, TAU};

#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub age: f32,
    pub phase: f32,
    pub side: f32,
    pub head: [f32; 2],
    pub eyes: [f32; 2],
    pub nap: f32,
    pub stretch: f32,
    pub held: f32,
    pub air: f32,
    pub squat: f32,
    pub walking: f32,
    pub running: f32,
    pub pitch: f32,
    pub happy: f32,
    pub mew: f32,
    pub roll: f32,
    pub bat: f32,
    pub golden: bool,
}

impl Default for Rig {
    fn default() -> Self {
        Self {
            age: 0.,
            phase: 0.,
            side: -1.,
            head: [0.; 2],
            eyes: [0.; 2],
            nap: 0.,
            stretch: 0.,
            held: 0.,
            air: 0.,
            squat: 0.,
            walking: 0.,
            running: 0.,
            pitch: 0.,
            happy: 0.,
            mew: 0.,
            roll: 0.,
            bat: 0.,
            golden: true,
        }
    }
}

impl Rig {
    pub fn update(&mut self, pet: &Pet, dt: f32) {
        let a = pet.action;
        let mix = |x: &mut f32, target: f32, speed: f32| {
            *x += (target - *x) * (1. - (-dt * speed).exp());
            if (target - *x).abs() < 0.001 {
                *x = target;
            }
        };
        let active = |v: bool| if v { 1. } else { 0. };
        let bell = |duration: f32| ((pet.elapsed / duration).min(1.) * PI).sin().max(0.);
        self.age = pet.age;
        self.phase = pet.phase;
        self.eyes = pet.gaze;
        let walking = matches!(a, Action::Walk | Action::Run);
        let watch = if a == Action::Watch {
            (pet.elapsed * 4.).sin()
        } else {
            0.
        };
        mix(&mut self.head[0], (self.eyes[0] + watch).clamp(-1., 1.), 6.);
        mix(&mut self.head[1], self.eyes[1], 6.);
        mix(&mut self.walking, active(walking), 14.);
        mix(&mut self.running, active(a == Action::Run), 14.);
        mix(
            &mut self.pitch,
            (pet.body.vy / 700.).clamp(-1., 1.) * active(a == Action::Air),
            10.,
        );
        if walking || a == Action::Bat {
            mix(&mut self.side, pet.direction, 18.);
        }
        mix(&mut self.nap, active(a == Action::Sleep), 6.);
        mix(&mut self.held, active(a == Action::Held), 38.);
        mix(&mut self.air, active(a == Action::Air), 16.);
        mix(
            &mut self.stretch,
            active(a == Action::Stretch) * bell(1.4),
            16.,
        );
        mix(
            &mut self.happy,
            active(matches!(a, Action::Purr | Action::Meow)),
            14.,
        );
        self.squat = active(a == Action::Land) * bell(0.23);
        self.mew = active(a == Action::Meow) * bell(0.55);
        self.roll = if a == Action::Roll {
            let t = (pet.elapsed / 1.15).min(1.);
            (t * t * (3. - 2. * t)) * TAU
        } else {
            0.
        };
        self.bat = active(a == Action::Bat) * bell(0.45);
    }
}
