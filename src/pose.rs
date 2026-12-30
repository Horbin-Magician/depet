//! Midnight's joint targets and damped motion, adapted from the supplied
//! Cat Cursor Windows Pose.cs. Coordinates are forward, left, up.
use crate::{
    behavior::{Action, Trick},
    config::Appearance,
    interaction::Zone,
};
use glam::{Vec2, Vec3, Vec4, vec2, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

mod canine;
pub(crate) use canine::DogGait;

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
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
    pub ear_tilt: f32,
    pub tongue: f32,
    pub paw_turn: f32,
    pub focus: Vec2,
    pub toe_pitch: Vec4,
    pub wag: Vec2,
    /// Lateral travel, vertical travel and twist of the loose hair, in head space.
    pub ruff: Vec3,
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
    pub twitch: f32,
    pub gaze: [f32; 2],
    pub zone: Zone,
    pub sway: f32,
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
    pub fn eyes(self, appearance: Appearance) -> Eyes {
        use Action::*;
        match self.action {
            Dog(Trick::Shake) if (0.16..0.92).contains(&self.elapsed) => Eyes::Closed,
            Dog(Trick::Wag) if (0.18..1.79).contains(&self.elapsed) => Eyes::Happy,
            Dog(Trick::Paw) if (0.54..0.91).contains(&self.elapsed) => Eyes::Happy,
            Roll if appearance == Appearance::Westie && (0.38..0.94).contains(&self.elapsed) => {
                Eyes::Happy
            }
            Sleep if self.elapsed > 0.8 => Eyes::Closed,
            Purr | Meow | Nuzzle | Knead => Eyes::Happy,
            Hello if (0.28..1.14).contains(&self.elapsed) => Eyes::Happy,
            Flinch if self.elapsed < 0.2 => Eyes::Closed,
            Lick | Wash | Belly => Eyes::Happy,
            Yawn if (0.35..1.4).contains(&self.elapsed) => Eyes::Closed,
            Doze if (0.7..2.05).contains(&self.elapsed) => Eyes::Closed,
            Wake if self.elapsed < 0.55 => Eyes::Closed,
            Stretch if self.elapsed > 0.35 && self.elapsed < 0.95 => Eyes::Closed,
            _ => Eyes::Open,
        }
    }

    pub fn target(self, appearance: Appearance) -> Pose {
        match appearance {
            Appearance::Midnight => self.cat_target(),
            Appearance::Westie => self.canine_target(),
        }
    }

    fn cat_target(self) -> Pose {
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
            zone,
            sway,
        } = self;
        let mut p = Pose::rest();
        match action {
            Watch | Purr | Meow | Bat | Land | Dog(_) | Fetch(_) => {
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
                    p.roll_y = 0.29 * sway * cos(heading);
                    p.ear_back += 0.43 * sway.abs();
                }
            }
            Sit => p.sit(time),
            Hello => {
                p.sit(time);
                let up = smooth(t / 0.30) * (1. - smooth((t - 1.01) / 0.37));
                let side = if cos(heading) < 0. { 1. } else { -1. };
                let paw = if side > 0. { &mut p.fl } else { &mut p.fr };
                *paw += vec3(15., side * (12. + 5. * sin(t * 13.)), 36.) * up;
                p.head_roll = side * 0.24 * up;
                p.head_yaw = side * 0.50;
                p.head_pitch += 0.13 * sin(t * 9.) * up;
                p.tail_side *= side;
                p.tail_side_curl *= side;
                p.tail_wave = 0.2;
            }
            Knead => {
                p.sit(time);
                let tap = sin(t * 10.);
                p.chest = vec3(8., 1.5 * tap, 28. + tap.abs());
                p.head = vec3(21., 1.8 * tap, 45. + 2. * tap.abs());
                p.head_yaw = wrap(-FRAC_PI_2 - heading).clamp(-0.50, 0.50);
                p.head_pitch = -0.07;
                p.fl = vec3(26. + 3. * tap, 8., 5. + 9. * tap.max(0.));
                p.fr = vec3(26. - 3. * tap, -8., 5. + 9. * (-tap).max(0.));
                p.tail_wave = 0.14;
            }
            Drape => {
                p.loaf(time);
                p.head = vec3(18., 0., 30. + sin(time * 1.4));
                p.head_pitch = -0.17;
                p.head_roll = 0.13 * sin(time * 1.7);
                p.fl = vec3(24. + 1.8 * sin(time * 2.3), 8., -9.);
                p.fr = vec3(23., -8., -12. + 2.5 * sin(time * 2.));
                p.tail_side_curl = 0.12;
                p.tail_side = 0.25;
                p.tail_wave = 0.25;
            }
            Peek => {
                p.head_roll = 0.30 * sin(t * 3.6);
                p.head.y += 4. * sin(t * 3.6);
                p.head_pitch = 0.20;
                p.head.x += 5.;
                p.head.z -= 7.;
                p.tail_up = 0.4;
            }
            Lick | Wash => p.groom(t, time, action == Wash, cos(heading) <= 0.),
            Loaf => {
                p.loaf(time);
                p.head = vec3(15., 0., 36. + sin(time * 1.6) * 0.7);
                p.fl = vec3(8., 4., 6.);
                p.fr = vec3(8., -4., 6.);
                p.head_roll = 0.;
                p.eye_open = 0.72;
            }
            Belly => p.belly(t, time),
            Yawn => {
                p.sit(time);
                let open = smooth(t / 0.70) * (1. - smooth((t - 1.05) / 0.50));
                p.mouth = open;
                p.head_pitch += 0.64 * open;
                p.head.z += 4. * open;
                p.ear_back = 0.6 * open;
                p.chest.z += 2. * open;
            }
            Doze => {
                p.sit(time);
                let nod = smooth(t / 1.85) * (1. - smooth((t - 1.96) / 0.20));
                let jolt = smooth((t - 1.96) / 0.16) * (1. - smooth((t - 2.12) / 0.48));
                p.eye_open = 1. - smooth(t / 0.9) + smooth((t - 1.95) / 0.15);
                p.head_pitch -= 0.8 * nod;
                p.head.x += 7. * nod;
                p.head.z += 3. * jolt - 14. * nod;
                p.head_roll += nod * 0.19;
                p.ear_back = 0.5 * nod;
            }
            Tilt => {
                let side = if cos(heading) <= 0. { 1. } else { -1. };
                p.head_roll = side * (0.42 - smooth((t - 1.1) / 0.35) * 0.58);
                p.head.y += p.head_roll * 6.;
                p.head.x += 3.;
                p.head_pitch = 0.14;
                p.ear_back = 0.35 * sin(t * 12.).max(0.);
                p.tail_side = 0.38 * sin(time * 3.);
            }
            Chase => {
                p.walk(phase);
                p.head_yaw = 1.06;
                p.head_roll = 0.27;
                p.head_pitch = -0.22;
                p.head = vec3(16., 11., 47.);
                p.chest.y += 5.;
                p.hip.y -= 3.;
                p.tail_up = 0.52;
                p.tail_curl = -0.08;
                p.tail_side = 0.95;
                p.tail_side_curl = 0.33;
                p.tail_wave = 0.16;
            }
            Pounce => {
                let crouch = smooth(t / 0.23) * (1. - smooth((t - 0.51) / 0.13));
                let spring = sin(PI * ((t - 0.55) / 0.52).clamp(0., 1.));
                p.hip.y = 4. * sin(t * 31.) * crouch;
                p.hip.z -= 6. * crouch;
                p.chest.z += 6. * spring - 13. * crouch;
                p.head.z += 6. * spring - 21. * crouch;
                p.head_pitch = 0.5 * spring;
                p.ear_back = 0.44 * crouch;
                p.lift = spring * 16.;
                let reach = vec3(29., 0., 25.) * spring;
                p.fl += reach;
                p.fr += reach;
                p.tail_up += 0.3 * crouch - 0.85 * spring;
                p.tail_curl = 0.08;
                p.tail_side = sin(time * 10.) * 0.38;
            }
            Startle => {
                let k = 1. - smooth((t - 0.27) / 0.5);
                p.chest.z += 8. * k;
                p.hip.z += 4. * k;
                p.head.x -= 4. * k;
                p.ear_back = k;
                p.tail_up = 1.62;
                p.tail_curl = 0.;
                p.tail_side = 0.5 * sin(t * 18.);
                p.squash = 0.045 * k;
            }
            Flinch => {
                let k = 1. - smooth((t - 0.16) / 0.54);
                p.head += vec3(-9., 0., 2.) * k;
                p.ear_back = 0.9 * k;
                p.chest.x -= 5. * k;
                p.tail_up += 0.5 * k;
            }
            Nuzzle => {
                let k = sin(PI * (t / 1.9).min(1.));
                p.head += vec3(11., 5. * sin(t * 5.), -4.) * k;
                p.chest.x += 5. * k;
                p.head_roll = 0.45 * sin(t * 5.) * k;
                p.tail_up += 0.6 * k;
                p.tail_curl -= 0.08 * k;
            }
            Stalk => {
                p.chest.z = 18.;
                p.hip.z = 25.;
                p.hip.y = sin(time * 18.) * 3.;
                p.head = vec3(27., 0., 36.);
                p.ear_back = 0.32;
                p.tail_side = sin(time * 8.) * 0.47;
                p.tail_up = 0.55;
                p.head_pitch = 0.2 - gaze[1] * 0.5;
                p.head_yaw = 0.28 * gaze[0];
            }
            Reach => {
                p.sit(time);
                let k = 0.5 + 0.5 * sin(t * 6.);
                let high = (-gaze[1]).max(0.);
                p.chest += vec3(3., 0., high * 6.);
                p.head += vec3(3., 0., high * 5.);
                p.head_pitch = 0.22 - gaze[1] * 0.6;
                p.head_yaw = 0.28 * gaze[0];
                let side = if cos(heading) <= 0. { 1. } else { -1. };
                let paw = vec3(32. + 10. * k, 10. * side, 31. + k * 9. + high * 22.);
                if side > 0. {
                    p.fl = paw;
                } else {
                    p.fr = paw;
                }
            }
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
                let lag = -sway * cos(heading) * 12.;
                p.fl = vec3(32. + lag, 5., 7.);
                p.fr = vec3(32. + lag, -5., 7.);
                p.hl.x += lag;
                p.hr.x += lag;
                p.head_roll += sway * 0.2;
                p.tail_side += sway * 0.5;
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
        if matches!(action, Meow | Purr) {
            let k = smooth(t / 0.12) * (1. - smooth((t - 0.55) / 0.48));
            p.react(zone, k, t, cos(heading) <= 0.);
        }
        match action {
            Sit | Sleep | Loaf | Doze | Yawn => {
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
        if matches!(action, Watch | Sit | Tilt | Loaf | Drape | Peek) {
            // Aim the head frame. The shader keeps both eyes fixed to its surface.
            p.head_yaw += gaze[0] * 0.38;
            p.head_pitch -= gaze[1] * 0.25;
        }
        if matches!(action, Watch | Sit | Walk | Tilt | Loaf | Drape | Peek) {
            if blink {
                p.eye_open = 0.;
            }
            if twitch > 0. {
                p.ear_back += 0.3;
            }
        }
        p
    }
}

impl Pose {
    fn react(&mut self, zone: Zone, k: f32, t: f32, left: bool) {
        let side = if left { 1. } else { -1. };
        match zone {
            Zone::Head => self.head_roll = side * 0.19 * k,
            Zone::Chin => {
                self.head_pitch += 0.55 * k;
                self.head.z += 5. * k;
            }
            Zone::Ear => {
                self.ear_back += 0.65 * k * (0.5 + 0.5 * sin(26. * t));
                self.head_roll = -0.46 * side * k;
            }
            Zone::Nose | Zone::Yarn => {
                self.head.x -= 9. * k;
                self.head_pitch -= 0.45 * k;
                self.ear_back += 0.45 * k;
            }
            Zone::Back => {
                self.hip.z += 6. * k;
                self.chest.z += 5. * k;
                self.head.z -= 6. * k;
                self.tail_up += 0.47 * k;
            }
            Zone::Belly => {
                self.roll_x = side * 0.55 * k;
                self.head_roll = -0.33 * side * k;
                self.fl += vec3(10., 0., 9.) * k;
                self.fr += vec3(10., 0., 9.) * k;
            }
            Zone::Paw => {
                let paw = if left { &mut self.fl } else { &mut self.fr };
                *paw += vec3(18., 4. * side, 25.) * k;
            }
            Zone::Tail => {
                self.head_yaw += 1.10 * side * k;
                self.head_pitch -= 0.45 * k;
                self.tail_side += k * sin(t * 15.);
            }
        }
    }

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

    // Lift the nearer paw to the mouth, then sweep it from the ear
    // across the cheek. Both movements share the same seated base.
    fn groom(&mut self, t: f32, time: f32, wash: bool, left: bool) {
        self.sit(time);
        let sign = if left { 1. } else { -1. };
        let cycle = 0.5 - 0.5 * cos(t * TAU * if wash { 1.25 } else { 1.65 });
        self.head = vec3(14., 2.5 * sign, 54. - cycle * 4.);
        self.head_pitch = -0.08 - 0.22 * cycle;
        self.head_yaw = sign * 0.43;
        self.head_roll = sign * (0.08 + 0.18 * cycle);
        self.ear_back = if wash { 0.64 * cycle } else { 0.18 };
        let paw = if wash {
            vec3(
                33. - 14. * cycle,
                sign * (13. + 11. * cycle),
                38. + 23. * cycle,
            )
        } else {
            self.mouth = cycle * 0.75;
            vec3(35., sign * 5., 38. + 2. * cycle)
        };
        if left { self.fl = paw } else { self.fr = paw }
    }

    fn belly(&mut self, t: f32, time: f32) {
        let ease = smooth(t / 0.86) * (1. - smooth((t - 3.1) / 0.86));
        self.hip = vec3(-16., 0., 26.);
        self.chest = vec3(10., 0., 26.);
        self.head = vec3(31., 0., 26. + 14. * (1. - ease));
        self.head_pitch = -0.16;
        self.head_roll = sin(time * 3.) * 0.21;
        self.tail_base = vec3(-10., 0., 0.);
        self.tail_up = 0.04;
        self.tail_curl = 0.;
        self.tail_side = 0.4;
        self.tail_side_curl = 0.27;
        self.ear_back = ease * 0.94;
        self.roll_x = (PI + sin(t * 4.8) * 0.33) * ease;
        self.lift = -3. * ease;
        self.tuck = 0.55 * ease;
        let kick = sin(time * 6.) * 4. * ease;
        self.fl += vec3(-8. * ease, 0., kick);
        self.fr += vec3(-8. * ease, 0., -kick);
        self.hl.x += 8. * ease;
        self.hr.x += 8. * ease;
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
    pub fn advance(&mut self, velocity: &mut Self, motion: Motion, look: Appearance, dt: f32) {
        use Action::*;
        let rate = match motion.action {
            Dog(Trick::Shake) => 54.,
            Dog(Trick::Bark | Trick::Dig | Trick::Bow) => 39.,
            Dog(_) => 25.,
            Bat => 46.,
            Walk | Run | Held | Roll | Chase | Pounce | Startle | Fetch(_) => 34.,
            Sit | Sleep | Loaf | Doze => 11.,
            _ => 19.,
        };
        if motion.action != Roll && self.roll_y.abs() > PI {
            self.roll_y = wrap(self.roll_y);
            velocity.roll_y = 0.;
        }
        let mut goal = motion.target(look);
        if look == Appearance::Westie {
            goal.follow_head(velocity, motion.turn);
        }
        if look == Appearance::Westie && motion.action == Roll {
            // Take the short arc across ±π, including if a roll is
            // repeated or interrupted by another request mid-turn.
            goal.roll_x = self.roll_x + wrap(goal.roll_x - self.roll_x);
        }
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
            ear_tilt:1.,0.6; tongue:1.1,0.8; paw_turn:1.35,0.9;
            eye_open:2.,1.; mouth:1.4,0.7; tuck:1.2,1.; squash:0.9,0.34; tail_wave:0.6,1.;
        }
        if look == Appearance::Westie {
            // Eyes acquire a target before the neck arrives. The loose
            // coat follows the skull, settling after it comes to a stop.
            spring! {
                focus:2.65,0.87; ruff:0.86,0.61; toe_pitch:1.65,0.85; wag:1.63,0.83;
            }
            if let Some(gait) = DogGait::travel(motion.action, motion.elapsed) {
                self.plant_paws(velocity, &goal, gait);
            }
        }
        if motion.action == Roll {
            if look == Appearance::Westie {
                self.roll_x = wrap(self.roll_x);
            }
            self.roll_y = goal.roll_y;
            velocity.roll_y = 0.;
        } else {
            self.tail_up = self.tail_up.max(-0.35);
            self.tail_curl = self.tail_curl.max(-0.12);
        }
        self.squash = self.squash.clamp(-0.22, 0.2);
        self.eye_open = self.eye_open.clamp(0., 1.);
        self.mouth = self.mouth.max(0.);
        self.tongue = self.tongue.clamp(0., 1.);
        self.tuck = self.tuck.clamp(0., 1.);
        self.ear_back = self.ear_back.clamp(-0.15, 1.);
    }
}
