//! Midnight's joint targets and damped motion, adapted from the supplied
//! Cat Cursor Windows Pose.cs. Coordinates are forward, left, up.
use crate::behavior::Action;
use glam::{Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

// The original trig helpers calculate in double precision and then narrow.
pub(crate) fn sin(a: f32) -> f32 {
    (a as f64).sin() as f32
}
pub(crate) fn cos(a: f32) -> f32 {
    (a as f64).cos() as f32
}
pub(crate) fn smooth(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}
pub(crate) fn wrap(a: f32) -> f32 {
    let a = a % TAU;
    if a > PI {
        a - TAU
    } else if a < -PI {
        a + TAU
    } else {
        a
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Pose {
    pub hip: Vec3,
    pub chest: Vec3,
    pub head: Vec3,
    pub fl: Vec3,
    pub fr: Vec3,
    pub hl: Vec3,
    pub hr: Vec3,
    pub tail_base: Vec3,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub ear_back: f32,
    pub tail_up: f32,
    pub tail_curl: f32,
    pub tail_side: f32,
    pub tail_side_curl: f32,
    pub roll_x: f32,
    pub roll_y: f32,
    pub lift: f32,
    pub hip_r: f32,
    pub chest_r: f32,
    pub eye_open: f32,
    pub mouth: f32,
    pub tuck: f32,
    pub squash: f32,
    pub tail_wave: f32,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Motion {
    pub action: Action,
    pub elapsed: f32,
    pub time: f32,
    pub phase: f32,
    pub heading: f32,
    pub push: f32,
    pub turn: f32,
    pub blink: bool,
    pub twitch: bool,
    pub gaze: [f32; 2],
}

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Eyes {
    Open,
    Happy,
    Closed,
}

fn foot(phase: f32, amplitude: f32, lift: f32) -> Vec3 {
    let p = phase - phase.floor();
    if p < 0.55 {
        return vec3(amplitude * (1. - 2. * p / 0.55), 0., 0.);
    }
    let q = (p - 0.55) / 0.45;
    vec3(amplitude * (-1. + 2. * smooth(q)), 0., lift * sin(PI * q))
}

impl Motion {
    pub fn eyes(self) -> Eyes {
        use Action::*;
        match self.action {
            Sleep if self.elapsed > 0.8 => Eyes::Closed,
            Purr | Meow => Eyes::Happy,
            Wake if self.elapsed < 0.55 => Eyes::Closed,
            Stretch if self.elapsed > 0.35 && self.elapsed < 0.95 => Eyes::Closed,
            _ => Eyes::Open,
        }
    }

    pub fn target(self) -> Pose {
        use Action::*;
        let Self {
            action,
            elapsed: t,
            time,
            phase,
            heading,
            push,
            turn,
            blink,
            twitch,
            gaze,
        } = self;
        let mut p = Pose::rest();
        match action {
            Watch | Purr | Meow | Bat | Land => {
                let breathe = sin(time * 2.4);
                p.head.z += breathe * 0.7;
                p.chest.z += breathe * 0.4;
                p.tail_up += sin(time * 1.7) * 0.14;
                p.tail_curl += sin(time * 1.7 - 0.9) * 0.1;
                p.tail_side = sin(time * 1.1) * 0.3;
            }
            Walk => p.walk(phase),
            Run | Air => {
                p.run(phase);
                if action == Air {
                    p.head.z += 4.;
                }
            }
            Sit => p.sit(time),
            Sleep if t < 0.45 => p.sit(time),
            Sleep => p.loaf(time),
            Wake if t < 0.12 => p.loaf(time),
            Wake if t < 0.65 => p.bow(),
            Stretch if t < 1.1 => {
                p.bow();
                p.tail_up += sin(time * 6.) * 0.1;
            }
            Stretch | Wake => {}
            Held => {
                p.walk(phase);
                p.bow();
                p.hip = vec3(-13., 0., 35.);
                p.chest = vec3(15., 0., 24.);
                p.head = vec3(25., 0., 41.);
                p.fl = vec3(32., 5., 7.);
                p.fr = vec3(32., -5., 7.);
            }
            Roll => {
                p.hip = vec3(-6., 0., 21.);
                p.chest = vec3(6., 0., 23.);
                p.head = vec3(9., 0., 27.);
                p.hip_r = 18.5;
                p.chest_r = 18.;
                p.fl = vec3(12., 5., 11.);
                p.fr = vec3(12., -5., 11.);
                p.hl = vec3(3., 7., 7.);
                p.hr = vec3(3., -7., 7.);
                p.head_pitch = -0.7;
                p.ear_back = 0.8;
                p.tuck = 1.;
                p.tail_base = vec3(-13., 0., -4.);
                p.tail_up = -1.2;
                p.tail_curl = 0.62;
                p.tail_wave = 0.;
                p.roll_y = t * 5.;
            }
        }

        match action {
            Bat => {
                let left = cos(heading) <= 0.;
                if t < 0.07 {
                    p.squash = 0.07;
                    p.chest.z += 4.;
                    p.head += vec3(-2., 0., 4.);
                    if left {
                        p.fl = vec3(25., 7., 32.);
                    } else {
                        p.fr = vec3(25., -7., 32.);
                    }
                } else if t < 0.3 {
                    p.chest = vec3(16., 0., 26.);
                    p.head = vec3(28., 0., 45.);
                    p.head_pitch = 0.05;
                    if left {
                        p.fl = vec3(32., 4., 5.);
                    } else {
                        p.fr = vec3(32., -4., 5.);
                    }
                    p.tail_up = 1.5;
                    p.squash = -0.07;
                }
            }
            Meow => {
                let k = smooth(t / 0.12) * (1. - smooth((t - 0.8) / 0.25));
                p.squash = 0.07 * k;
                p.head_pitch = 0.24 + 0.3 * k;
                p.head.z += 3. * k;
                p.mouth = k;
                p.ear_back = 0.35 * k;
            }
            Purr => {
                p.head.y = sin(time * 40.) * 0.5;
                p.hip.y = -p.head.y;
                p.head_pitch = 0.22;
                let a = foot(phase, 3., 4.);
                let b = foot(phase + 0.5, 3., 4.);
                p.fl += a;
                p.hr += a;
                p.fr += b;
                p.hl += b;
            }
            Land => p.squash = -0.12 * sin(PI * (t / 0.23).min(1.)),
            _ => {}
        }
        let look = wrap(-FRAC_PI_2 - heading);
        match action {
            Sit | Sleep => {
                p.head_yaw = look.clamp(-0.5, 0.5);
                let side = if cos(heading) <= 0. { 1. } else { -1. };
                p.tail_side *= side;
                p.tail_side_curl *= side;
            }
            Watch | Land => p.head_yaw = look.clamp(-0.25, 0.25),
            _ => {}
        }
        if matches!(action, Watch | Walk | Run) {
            let lean = push * 6.;
            let bend = (turn * 0.09).clamp(-1., 1.);
            p.chest.x -= lean * 0.4;
            p.head.x -= lean;
            p.head.z -= lean.abs() * 0.3;
            p.hip.z -= (-lean).max(0.) * 0.6;
            p.ear_back += push.max(0.) * 0.5;
            p.tail_up -= push * 0.12;
            p.tail_side -= bend * 0.8;
            p.tail_side_curl -= bend * 0.05;
            p.head_yaw += bend * 0.35;
            p.head_roll -= bend * 0.16;
            p.head.y += bend * 3.;
            p.hip.y -= bend * 2.;
        }
        if matches!(action, Watch | Sit) {
            // Aim the head frame. The shader keeps both eyes fixed to its surface.
            p.head_yaw += gaze[0] * 0.38;
            p.head_pitch -= gaze[1] * 0.25;
        }
        if matches!(action, Watch | Sit | Walk) {
            if blink {
                p.eye_open = 0.;
            }
            if twitch {
                p.ear_back += 0.3;
            }
        }
        p
    }
}

impl Pose {
    fn rest() -> Self {
        Self {
            hip: vec3(-17., 0., 33.),
            chest: vec3(11., 0., 34.),
            head: vec3(23., 0., 58.),
            fl: vec3(13., 7., 5.),
            fr: vec3(13., -7., 5.),
            hl: vec3(-20., 7.5, 5.),
            hr: vec3(-20., -7.5, 5.),
            tail_base: vec3(-11., 0., 7.),
            head_pitch: 0.24,
            tail_up: 0.98,
            tail_curl: 0.135,
            hip_r: 14.5,
            chest_r: 13.5,
            eye_open: 1.,
            tail_wave: 0.1,
            ..Self::default()
        }
    }

    fn walk(&mut self, phase: f32) {
        let w = phase * 2. * PI;
        self.fl += foot(phase, 11., 8.);
        self.hr += foot(phase + 0.08, 11., 7.);
        self.fr += foot(phase + 0.5, 11., 8.);
        self.hl += foot(phase + 0.58, 11., 7.);
        let bob = sin(w * 2.) * 1.6;
        self.hip.z += bob;
        self.chest.z -= bob * 0.6;
        self.head.z -= bob * 0.5;
        self.head.x += sin(w * 2. + 0.6) * 0.9;
        self.hip.y = sin(w) * 1.2;
        self.chest.y = -sin(w);
        self.tail_up = 0.95 + sin(w * 2.) * 0.07;
        self.tail_side = sin(w) * 0.32;
        self.tail_curl = 0.15;
        self.tail_wave = 0.14;
        self.squash = sin(w * 2. + 0.5) * 0.022;
        self.head_roll = sin(w) * 0.045;
    }
    fn run(&mut self, phase: f32) {
        let w = phase * 2. * PI;
        let (s, c) = (sin(w), cos(w));
        self.hip = vec3(-18. - s * 4., 0., 29. + c * 4.);
        self.chest = vec3(12. + s * 4., 0., 30. - c * 3.);
        self.head = vec3(27. + s * 3., 0., 50. - c * 2.5);
        self.lift = s.max(0.) * 7.;
        self.fl = vec3(14. + s * 20., 6., 5. + c.max(0.) * 9.);
        self.fr = vec3(
            14. + sin(w - 0.5) * 20.,
            -6.,
            5. + cos(w - 0.5).max(0.) * 9.,
        );
        self.hl = vec3(-17. - s * 19., 6.5, 5. + (-c).max(0.) * 7.);
        self.hr = vec3(
            -17. - sin(w - 0.4) * 19.,
            -6.5,
            5. + (-cos(w - 0.4)).max(0.) * 7.,
        );
        self.squash = s * 0.05;
        self.tail_up = 0.6 + c * 0.2;
        self.tail_curl = 0.07 + s * 0.05;
        self.tail_wave = 0.16;
        self.ear_back = 0.35;
        self.hip_r = 13.5;
        self.chest_r = 12.5;
    }
    fn sit(&mut self, time: f32) {
        let b = sin(time * 2.1);
        self.hip = vec3(-8., 0., 17.);
        self.chest = vec3(4., 0., 38. + b * 0.5);
        self.head = vec3(9., 0., 63. + b * 0.8);
        self.hip_r = 18.5 + b * 0.2;
        self.chest_r = 14.5;
        self.fl = vec3(12., 5., 5.);
        self.fr = vec3(12., -5., 5.);
        self.hl = vec3(5., 11., 5.);
        self.hr = vec3(5., -11., 5.);
        self.tail_base = vec3(-13., 0., -10.);
        self.tail_up = -0.1;
        self.tail_curl = 0.07 + sin(time * 1.3).max(0.) * 0.09;
        self.tail_side = 0.85 + sin(time * 0.9) * 0.12;
        self.tail_side_curl = 0.25 + sin(time * 0.9 - 0.8) * 0.07;
        self.tail_wave = 0.;
    }
    fn loaf(&mut self, time: f32) {
        let b = sin(time * 1.6);
        self.hip = vec3(-12., 0., 15. + b * 0.5);
        self.chest = vec3(6., 0., 14.);
        self.head = vec3(17., 3., 20. + b * 0.5);
        self.hip_r = 16. + b * 0.5;
        self.chest_r = 14.;
        self.fl = vec3(14., 7., 5.);
        self.fr = vec3(14., -7., 5.);
        self.hl = vec3(-6., 11., 5.);
        self.hr = vec3(-6., -11., 5.);
        self.head_pitch = 0.1;
        self.head_roll = 0.13;
        self.tail_base = vec3(-13., 0., -9.);
        self.tail_up = 0.;
        self.tail_curl = 0.;
        self.tail_side = 1.;
        self.tail_side_curl = 0.42;
        self.tail_wave = 0.;
    }
    fn bow(&mut self) {
        self.hip = vec3(-14., 0., 37.);
        self.chest = vec3(15., 0., 19.);
        self.head = vec3(24., 0., 34.);
        self.head_pitch = 0.2;
        self.fl = vec3(35., 6., 5.);
        self.fr = vec3(35., -6., 5.);
        self.tail_up = 1.2;
        self.tail_curl = 0.1;
    }

    /// Per-channel speed and damping. Apply springs by field so this does
    /// not depend on struct padding or on glam's SIMD representation.
    pub fn advance(&mut self, velocity: &mut Self, motion: Motion, dt: f32) {
        use Action::*;
        let rate = match motion.action {
            Bat => 46.,
            Walk | Run | Held | Roll => 34.,
            Sit | Sleep => 11.,
            _ => 19.,
        };
        if motion.action != Roll && self.roll_y.abs() > PI {
            self.roll_y = wrap(self.roll_y);
            velocity.roll_y = 0.;
        }
        let goal = motion.target();
        let dt = dt.min(0.05);
        let steps = ((dt * 240.).ceil() as u32).max(1);
        let h = dt / steps as f32;
        macro_rules! spring {
            ($($channel:ident: $speed:literal, $calm:literal;)*) => {$({
                let w=rate*$speed;
                let mut x=self.$channel;
                let mut v=velocity.$channel;
                for _ in 0..steps {
                    v=(v+w*w*h*(goal.$channel-x))/(1.+2.*$calm*w*h);
                    x+=v*h;
                }
                self.$channel=x;
                velocity.$channel=v;
            })*};
        }
        spring! {
            hip:1.,0.68; chest:1.,0.68; head:0.82,0.55;
            fl:1.5,1.; fr:1.5,1.; hl:1.5,1.; hr:1.5,1.; tail_base:1.,1.;
            head_yaw:0.8,0.6; head_pitch:0.8,0.5; head_roll:0.7,0.5; ear_back:0.95,0.35;
            tail_up:0.55,0.75; tail_curl:0.42,0.7; tail_side:0.5,0.5; tail_side_curl:0.4,0.55;
            roll_x:0.8,0.8; roll_y:0.8,1.; lift:1.,0.8; hip_r:1.,0.6; chest_r:1.,0.6;
            eye_open:2.,1.; mouth:1.4,0.7; tuck:1.2,1.; squash:0.9,0.34; tail_wave:0.6,1.;
        }
        if motion.action == Roll {
            self.roll_y = goal.roll_y;
            velocity.roll_y = 0.;
        } else {
            self.tail_up = self.tail_up.max(-0.35);
            self.tail_curl = self.tail_curl.max(-0.12);
        }
        self.squash = self.squash.clamp(-0.22, 0.2);
        self.eye_open = self.eye_open.clamp(0., 1.);
        self.mouth = self.mouth.max(0.);
        self.tuck = self.tuck.clamp(0., 1.);
        self.ear_back = self.ear_back.clamp(-0.15, 1.);
    }
}
