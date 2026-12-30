//! Canine joint targets. Distances are in rig units, forward / left / up.
//! Step phases follow travelled distance. A trick uses its own elapsed time
//! so a tap always starts at the same point in its sound and movement.
use super::*;
use crate::behavior::Retrieve;

/// Distance in rig units covered from one plant of a paw to the next.
/// Picking up the toy includes a standing pivot before forward travel.
#[derive(Clone, Copy)]
pub(crate) struct DogGait {
    pub length: f32,
    pub elapsed: f32,
}

impl DogGait {
    const WALK: f32 = 55.;
    const GALLOP: f32 = 106.;

    pub fn travel(action: Action, t: f32) -> Option<Self> {
        let (length, elapsed) = match action {
            Action::Walk => (Self::WALK, t),
            Action::Run => (Self::GALLOP, t),
            Action::Fetch(Retrieve::Carry) => (Self::GALLOP, (t - Retrieve::TURN).max(0.)),
            _ => return None,
        };
        Some(Self { length, elapsed })
    }
}

fn envelope(t: f32, start: f32, up: f32, down: f32, end: f32) -> f32 {
    smooth((t - start) / (up - start)) * (1. - smooth((t - down) / (end - down)))
}

impl Motion {
    pub(super) fn canine_target(self) -> Pose {
        use Action::*;
        let t = self.elapsed;
        let time = self.time;
        let side = if cos(self.heading) <= 0. { 1. } else { -1. };
        let face = wrap(-FRAC_PI_2 - self.heading).clamp(-1.1, 1.1);
        let mut p = Pose::stand(time);
        match self.action {
            Dog(trick) => self.trick(&mut p, trick, side, face),
            Fetch(stage) => {
                let lower = match stage {
                    Retrieve::PickUp => smooth(t / 0.26),
                    Retrieve::Carry => 1. - smooth(t / 0.15),
                    Retrieve::Give => smooth((t - 0.12) / 0.36),
                };
                if stage == Retrieve::Carry && t >= Retrieve::TURN {
                    p.stride(self.phase, true);
                }
                // Grasp the top of the ball, then let the head absorb
                // most of the bounce of the return gallop.
                p.head.x = 20. + 3. * lower;
                p.head.z = 54. + 0.35 * (p.chest.z - 31.) - 7. * lower;
                p.head_pitch = 0.13 - 0.14 * lower;
                if stage == Retrieve::Carry && t < Retrieve::TURN {
                    // Two diagonal steps shift the shoulders over the
                    // supporting forepaw while the other foot comes round.
                    let pivot = Retrieve::pivot(t);
                    let plant = sin(TAU * pivot);
                    let bend = sin(PI * pivot);
                    let lift = envelope(t, 0., 0.17, 0.28, Retrieve::TURN);
                    p.head.z += 7. * lift;
                    p.head_pitch += 0.18 * lift;
                    p.fl.z += 10. * plant.max(0.);
                    p.hr.z += 6. * plant.max(0.);
                    p.fr.z += 10. * (-plant).max(0.);
                    p.hl.z += 6. * (-plant).max(0.);
                    p.chest += vec3(1., -3. * plant, -3. * bend);
                    p.tail_side -= 0.65 * bend * (self.turn * 0.15).clamp(-1., 1.);
                    p.ear_back = 0.35 * bend;
                }
                p.head_yaw = 0.14 * face * (1. - lower);
                p.chest += vec3(4., 0., -6.5) * lower;
                p.fl.x += 5. * lower;
                p.tail_wave = if stage == Retrieve::Give { 0.62 } else { 0.24 };
                p.mouth = 0.6;
            }
            Watch | Land => {
                p.head_yaw = face * 0.76;
                p.head_roll = -0.075 * face + 0.04 * sin(1.44 * time);
                p.head_pitch = 0.18;
                if self.action == Watch {
                    // Shift weight onto the near foot before offering
                    // the other one. The elbow rises before the paw reaches.
                    let stance = cos(self.heading);
                    p.hr.x -= 3.5 * stance;
                    p.hl.x += 3.5 * stance;
                    let beat = (time + 2.).rem_euclid(11.9) - 2.;
                    let brace = stance.abs() * envelope(beat, -1.16, -0.62, 0.71, 1.24);
                    let lift = stance.abs() * envelope(beat, -0.83, -0.37, 0.33, 0.96);
                    let reach = stance.abs() * envelope(beat, -0.65, -0.18, 0.28, 0.87);
                    let paw = if side > 0. { &mut p.fr } else { &mut p.fl };
                    *paw += vec3(17. * reach, -side * 1.5 * lift, 14. * lift);
                    p.chest.y += side * 2.48 * brace;
                    p.hip.y += side * 0.93 * brace;
                    p.head.y += side * (1.12 * brace - 1.7 * reach);
                    p.head_roll -= side * 0.061 * reach;
                    p.ear_tilt += side * 0.076 * lift;
                    let open = 1. - smooth((-cos(time * 0.86 + 0.21 * sin(time)) - 0.12) / 0.45);
                    p.pant(time, (0.872 + 0.05 * sin(3.1 * time)) * open);
                } else {
                    p.squash = -0.115 * sin(PI * (t / 0.23).min(1.));
                    p.ear_back = 0.48 * (1. - smooth(t / 0.22));
                }
            }
            Sit => {
                p.sit_dog(time, side);
                p.head_yaw = 0.83 * face;
                p.head_roll = 0.08 * sin(time * 1.3);
                p.pant(time, 0.72 * smooth((sin(0.87 * time) + 0.19) / 0.7));
            }
            Walk | Run | Chase => {
                p.stride(self.phase, self.action == Run);
                if self.action == Chase {
                    p.head_yaw = 1.17;
                    p.head_roll = -0.21;
                    p.head = vec3(17., 12., 51.);
                    p.chest.y = 6.;
                    p.hip.y = -3.;
                    p.tail_up = 0.72;
                    p.tail_side = 0.84;
                } else {
                    p.head_yaw = face * 0.16;
                    let bend = (self.turn * 0.095).clamp(-1., 1.);
                    p.head_yaw += bend * 0.30;
                    p.head_roll -= bend * 0.12;
                    p.head.y += bend * 3.;
                    p.head.x -= 4. * self.push;
                    p.chest.x -= 2. * self.push;
                    p.ear_back += self.push.max(0.) * 0.28;
                    p.tail_side -= bend * 0.48;
                }
                p.pant(time, if self.action == Run { 0.97 } else { 0.67 });
            }
            Tilt | Hello => self.trick(
                &mut p,
                if self.action == Hello {
                    Trick::Paw
                } else {
                    Trick::Listen
                },
                side,
                face,
            ),
            Nuzzle => {
                let lean = sin(PI * (t / 1.9).min(1.));
                p.head += vec3(10., 5. * sin(t * 5.), -4.) * lean;
                p.chest.x += 4. * lean;
                p.head_roll = 0.46 * sin(t * 5.) * lean;
                p.tail_wave = 0.45;
                p.pant(t, 0.66 * lean);
            }
            Stalk | Pounce | Stretch | Wake => {
                let jump = self.action == Pounce;
                let invite = match self.action {
                    Stretch => envelope(t, 0., 0.26, 0.96, 1.34),
                    Wake => envelope(t, 0., 0.24, 0.51, 0.87),
                    Pounce => envelope(t, 0., 0.22, 0.47, 0.61),
                    _ => 0.88 + 0.12 * sin(5. * t),
                };
                p.bow_dog(invite);
                if jump {
                    // Same take-off and touchdown interval as Pet::step.
                    let flight = ((t - 0.55) / 0.52).clamp(0., 1.);
                    let spring = 4. * flight * (1. - flight);
                    p.lift = spring * 17.;
                    p.fl += vec3(22., 0., 17.) * spring;
                    p.fr += vec3(18., 0., 13.) * spring;
                    p.hl += vec3(-12., 0., 7.) * spring;
                    p.hr += vec3(-9., 0., 6.) * spring;
                    p.head_pitch += 0.18 * spring;
                    p.ear_back += 0.52 * spring;
                    p.tail_up -= 0.66 * spring;
                }
                if matches!(self.action, Stalk | Pounce) {
                    p.hip.y += 3.1 * sin(17. * t) * invite;
                    p.tail_wave = 0.49;
                    p.head_pitch -= 0.22 * self.gaze[1];
                    p.head_yaw = face * 0.20;
                } else {
                    p.head_yaw = face * 0.62;
                }
            }
            Reach => {
                // Rock onto the haunches, begging with two loose front paws.
                p.sit_dog(time, side);
                let high = (-self.gaze[1]).max(0.);
                let bounce = sin(t * 6.7);
                p.chest += vec3(-2., 0., high * 6.);
                p.head += vec3(3., 0., high * 5.);
                p.head_pitch = 0.29 - self.gaze[1] * 0.57;
                p.head_yaw = face * 0.27;
                p.fl = vec3(31., 9., 27. + bounce * 5. + high * 9.);
                p.fr = vec3(32., -9., 26. - bounce * 5. + high * 9.);
                p.tail_wave = 0.32;
                p.pant(time, 0.64);
            }
            Bat => {
                // A brisk nose bump aimed at the centre of the ball.
                let dip = envelope(t, -0.05, 0.06, 0.14, 0.39);
                p.chest += vec3(3., 0., -8.) * dip;
                p.head += vec3(6., 0., -20.) * dip;
                p.head_pitch -= 0.53 * dip;
                p.head_yaw = face * 0.13;
                p.fl.x += dip * 8.;
                p.tail_wave = 0.58;
            }
            Sleep | Loaf | Drape => {
                p.lie_down(time, side);
                p.head_yaw = face * 0.66;
                if self.action == Drape {
                    p.fl = vec3(27., 10., -8. + 1.7 * sin(time * 2.));
                    p.fr = vec3(26., -10., -11. + 1.7 * cos(time * 2.));
                    p.head.z += 4.;
                } else if self.action == Loaf {
                    p.head.z += 7.;
                    p.eye_open = 0.86;
                } else {
                    p.eye_open = 1. - smooth((t - 0.18) / 0.52);
                    p.head_roll = side * 0.14;
                    p.ear_tilt = 0.075 * sin(time * 1.2);
                }
            }
            Yawn | Doze => {
                p.sit_dog(time, side);
                p.head_yaw = 0.8 * face;
                if self.action == Yawn {
                    let wide = envelope(t, 0.1, 0.65, 1., 1.58);
                    p.head_pitch += 0.48 * wide;
                    p.head.z += 4. * wide;
                    p.mouth = wide;
                    p.tongue = 0.65 * wide;
                    p.ear_back = 0.62 * wide;
                } else {
                    let nod = envelope(t, 0., 1.85, 1.98, 2.23);
                    p.head_pitch -= 0.54 * nod;
                    p.head += vec3(5., 0., -12.) * nod;
                    p.head_roll = side * 0.19 * nod;
                    p.ear_back = 0.44 * nod;
                }
            }
            Held | Air => {
                let swing = self.sway * cos(self.heading);
                let kick = 3.6 * sin(TAU * self.phase);
                p.head_yaw = 0.55 * face;
                p.head_roll = 0.22 * self.sway;
                p.ear_back = 0.23 + 0.51 * swing.abs();
                p.tail_up = 0.34;
                p.tail_side = 0.4 * self.sway;
                p.fl += vec3(6. + kick, 0., 4.);
                p.fr += vec3(6. - kick, 0., 4.);
                p.hl.x -= 6. + kick;
                p.hr.x -= 6. - kick;
                if self.action == Held {
                    p.hip.z += 4.;
                    p.head.z -= 6.;
                    p.tail_up = -0.22;
                    p.fl.x -= swing * 14.;
                    p.fr.x -= swing * 14.;
                    p.hl.x -= swing * 11.;
                    p.hr.x -= swing * 11.;
                } else {
                    p.roll_y = 0.3 * swing;
                    p.fl.z += 7.;
                    p.fr.z += 7.;
                    p.hl.z += 4.;
                    p.hr.z += 4.;
                }
            }
            Roll | Belly => {
                let rolling = self.action == Roll;
                let down = if rolling {
                    envelope(t, 0., 0.20, 1.06, TAU / 5.)
                } else {
                    envelope(t, 0., 0.32, 3.68, 4.)
                };
                // Roll over a shoulder along the spine. The slower idle
                // version stops on the back, gives a kick and rolls back.
                let angle = if rolling {
                    side * TAU * smooth((t - 0.18) / 0.88)
                } else {
                    side * (2.66 + 0.21 * sin(t * 5.5)) * envelope(t, 0.20, 0.95, 3.04, 3.8)
                };
                p.roll_over(t, down, angle, face);
            }
            Peek => {
                let tilt = sin(t * 3.6);
                p.head_yaw = face * 0.48;
                p.head_roll = 0.32 * tilt;
                p.head += vec3(5., 4. * tilt, -6.);
                p.chest += vec3(2., 2. * tilt, -3.);
                p.ear_tilt = 0.25 * tilt;
                p.tail_wave = 0.35;
            }
            Startle | Flinch => {
                let jump = self.action == Startle;
                let recoil = 1. - smooth((t - if jump { 0.25 } else { 0.13 }) / 0.5);
                p.head_yaw = face * 0.71;
                p.head += vec3(-7., 0., 2.) * recoil;
                p.ear_back = 0.84 * recoil;
                p.tail_up -= 0.95 * recoil;
                p.tail_side = side * 0.37 * recoil;
                p.chest.x -= 4. * recoil;
                if jump {
                    let hop = sin(PI * (t / 0.34).min(1.));
                    p.lift = 6. * hop;
                    p.fl.z += 7.4 * hop;
                    p.fr.z += 5.3 * hop;
                    p.head_pitch += 0.19 * hop;
                    p.squash = -0.09 * envelope(t, 0.26, 0.38, 0.46, 0.7);
                }
            }
            // Cat-only gestures are cancelled when the appearance changes.
            Lick | Wash | Knead | Purr | Meow => {}
        }
        if matches!(self.action, Watch | Sit | Tilt | Loaf | Drape | Peek) {
            let target = vec2(self.gaze[0], -self.gaze[1]);
            // Brief, unequal glances during a long wait. A nearby pointer
            // or ball takes priority and the eyes lead the head turn.
            let quiet = 1. - smooth(target.length() * 3.);
            let now = time.rem_euclid(12.8);
            let look =
                envelope(now, 3.18, 3.31, 3.91, 4.32) - 0.7 * envelope(now, 8.4, 8.64, 9.4, 9.69);
            p.focus = target + vec2(0.54 * look, 0.2 * look.abs()) * quiet;
            p.head_yaw += target.x * 0.42 + 0.148 * quiet * look;
            p.head_pitch += target.y * 0.26 + 0.04 * quiet * look.abs();
            p.head_roll -= 0.076 * p.focus.x;
            p.ear_tilt -= 0.095 * p.focus.x;
        }
        if matches!(self.action, Watch | Sit | Walk | Loaf | Drape | Peek) {
            if self.blink {
                p.eye_open = 0.;
                p.head.z -= 0.43;
            }
            if self.twitch > 0. {
                // Flick one ear towards a sound, then let it spring back.
                let t = self.twitch;
                let ear = if sin(2.1 * (time - t)) > 0. { 1. } else { -1. };
                let flick = envelope(t, 0., 0.052, 0.097, 0.177)
                    - 0.24 * envelope(t, 0.145, 0.194, 0.204, 0.25);
                p.ear_back += 0.23 * flick;
                p.ear_tilt += ear * 0.24 * flick;
            }
        }
        // Sample the complete wave before spring integration. Switching
        // from a gesture clock to the idle clock must never snap the tip.
        let phase = if matches!(self.action, Dog(_)) {
            t * 14.2
        } else {
            time * 14.2 + 0.42 * sin(2.22 * time)
        };
        p.wag = vec2(sin(phase), cos(phase)) * p.tail_wave;
        p
    }

    fn trick(self, p: &mut Pose, trick: Trick, side: f32, face: f32) {
        let t = self.elapsed;
        p.head_yaw = face * 0.79;
        match trick {
            Trick::Bark => {
                p.bark(envelope(t, 0.0, 0.10, 0.16, 0.32));
                // A small recoil in the chest after the bark.
                let settle = envelope(t, 0.17, 0.29, 0.35, 0.65);
                p.chest += vec3(-2., 0., -1.3) * settle;
                p.head_pitch -= 0.086 * settle;
                p.head_roll = side * 0.14 * envelope(t, 0.15, 0.34, 0.68, 1.05);
                p.ear_tilt = side * 0.18 * envelope(t, 0.24, 0.37, 0.43, 0.61);
                p.tail_wave = 0.53;
            }
            Trick::Listen => {
                // Locate the sound with the eyes and one ear. The head
                // follows, pauses and makes a smaller tilt back the other way.
                let listen =
                    envelope(t, 0., 0.09, 0.76, 1.01) - 0.57 * envelope(t, 0.89, 1.02, 1.32, 1.56);
                let cock = envelope(t, 0.06, 0.34, 0.81, 1.20)
                    - 0.55 * envelope(t, 0.95, 1.26, 1.42, 1.71);
                p.focus = vec2(side * 0.54 * listen, 0.42 * listen.abs());
                p.head_roll = side * 0.49 * cock;
                p.head_yaw += side * 0.11 * cock;
                p.head += vec3(3.36 * cock, -side * 3.86 * cock, 1.56 * listen.abs());
                p.head_pitch = 0.25 + 0.112 * cock;
                p.chest.x += 1.9 * cock;
                p.ear_tilt = side * (0.31 * cock - 0.24 * (listen - cock));
                p.ear_back = 0.17 * listen.abs();
                p.tail_wave = 0.11 - 0.074 * listen.abs();
            }
            Trick::Paw => {
                p.sit_dog(self.time, side);
                let brace = envelope(t, 0.01, 0.28, 1.43, 1.84);
                let lift = envelope(t, 0.11, 0.46, 1.36, 1.77);
                let reach = envelope(t, 0.22, 0.56, 1.30, 1.62);
                p.chest.y += side * 3.85 * brace;
                p.hip.y += side * 1.25 * brace;
                // Counterbalance the offered paw over the supporting leg
                // so the cheek clears the toes as they turn towards us.
                p.head += vec3(-3.58, side * 4.3, 1.95) * brace;
                p.head_yaw = 0.84 * face;
                p.head_roll = -0.22 * side * lift;
                p.head_pitch -= 0.135 * (brace - reach);
                p.ear_tilt = 0.15 * side * reach;
                let paw = if side > 0. { &mut p.fr } else { &mut p.fl };
                let bob = sin((t - 0.55) * 10.) * reach;
                *paw += vec3(
                    8. * lift + 18.3 * reach - 0.47 * bob,
                    -side * (8.2 * lift + 0.76 * bob),
                    18.67 * lift + 1.61 * bob,
                );
                p.paw_turn = side * (0.27 * lift + 0.73 * reach - 0.073 * bob);
                p.bark(0.83 * envelope(t, 0.41, 0.51, 0.57, 0.71));
                p.pant(t, 0.74 * envelope(t, 0.60, 0.85, 1.43, 1.78));
                p.tail_wave = 0.37;
            }
            Trick::Bow => {
                let invite = envelope(t, 0.04, 0.35, 1.14, 1.55);
                let spring = envelope(t, 0., 0.085, 0.125, 0.245);
                let rise = envelope(t, 1.21, 1.42, 1.45, 1.67);
                p.bow_dog(invite);
                p.head.z += 4.5 * invite + 2.61 * (spring + rise);
                p.chest.x -= 3.2 * spring;
                p.fl += vec3(6., 3., 0.) * invite;
                p.fr += vec3(6., -3., 0.) * invite;
                p.fl.z += 6.7 * spring + 3.5 * rise;
                p.fr.z += 4.9 * envelope(t, 0.05, 0.17, 0.21, 0.30) + 6.8 * rise;
                p.head_yaw = face * 0.61;
                p.hip.y = 3. * invite * sin(14.2 * t);
                p.ear_back += 0.22 * spring + 0.18 * rise;
                p.tail_wave = 0.63;
                p.bark(envelope(t, 0.32, 0.42, 0.47, 0.57) + envelope(t, 0.58, 0.68, 0.74, 0.92));
                p.pant(t, 0.88 * envelope(t, 0.85, 1.1, 1.38, 1.76));
            }
            Trick::Sniff => {
                let down = envelope(t, 0., 0.39, 1.48, 1.92);
                // Five breaths in sniff.wav. Lead the sound by the time
                // needed to move the muzzle on its damped neck joint.
                let sniff = [0.411, 0.668, 0.834, 1.049, 1.217]
                    .into_iter()
                    .map(|at| 1. - smooth((t - at).abs() / 0.088))
                    .sum::<f32>();
                let sweep = sin((t - 0.37) * 5.);
                p.head += vec3(
                    5.7 * down + 1.87 * sniff,
                    5. * sweep * down,
                    -27.1 * down - 1.56 * sniff,
                );
                p.chest += vec3(4., 1.68 * sweep, -7.1) * down;
                p.head_yaw += (0.22 * sweep - 0.23 * face) * down;
                p.head_pitch -= 0.70 * down + 0.077 * sniff;
                p.focus = vec2(0.35 * sweep, -0.64) * down;
                p.ear_back = 0.29 * down;
                p.ear_tilt = side * 0.18 * sweep * down;
                p.fl.x += 7. * down;
                p.tail_wave = 0.20;
            }
            Trick::Dig => {
                let dig = envelope(t, 0., 0.34, 1.41, 1.83);
                let step = (t - Trick::DIG_START) / (2. * Trick::DIG_INTERVAL);
                let rake = |phase: f32| {
                    let q = phase.rem_euclid(1.);
                    let lift = ((q - 0.43) / 0.57).clamp(0., 1.);
                    let reach = 1. - smooth(q / 0.43) + smooth(lift);
                    vec3(-1. + 34. * reach, 0., 13. * sin(PI * lift)) * dig
                };
                p.fl += rake(step);
                p.fr += rake(step + 0.5);
                p.hip.z += 4. * dig;
                p.chest += vec3(5., 2.1 * sin(TAU * step), -6.) * dig;
                p.head += vec3(-1., 0., -4.5 + 1.75 * cos(2. * TAU * step)) * dig;
                p.head_pitch -= 0.29 * dig;
                p.head_yaw -= 0.17 * face * dig;
                p.ear_back = 0.35 * dig;
                p.tail_wave = 0.33;
            }
            Trick::Shake => {
                // A travelling wave, from the nose through the shoulders
                // to the rump. The four feet stay planted.
                let wave = |lag: f32| {
                    let s = t - lag;
                    envelope(s, 0.07, 0.23, 0.53, 0.94) * sin(s * (32. - 6. * s))
                };
                p.head_roll = 0.60 * wave(0.);
                p.head_yaw += 0.49 * wave(0.025);
                p.head.y = 6. * wave(0.035);
                p.ear_back = 0.68 * envelope(t, 0.04, 0.2, 0.63, 1.05);
                p.ear_tilt = 0.38 * wave(0.081) - side * 0.21 * envelope(t, 0.92, 1.04, 1.07, 1.26);
                p.chest.y = 4.2 * wave(0.095);
                p.hip.y = 3.3 * wave(0.16);
                p.tail_side = 0.66 * wave(0.22);
                p.tail_wave = 0.08;
            }
            Trick::Wag => {
                let happy = envelope(t, 0., 0.19, 1.69, 2.13);
                let swing = sin(t * 14.2) * happy;
                p.hip.y += 4.5 * swing;
                p.chest.y -= 2. * swing;
                p.head_roll = side * 0.21 * happy + 0.06 * swing;
                p.head.z += 2. * swing * swing;
                p.tail_wave = 0.19 + 0.59 * happy;
                p.ear_back = 0.33 * happy;
                p.pant(t, 0.94 * happy);
                if self.zone == Zone::Chin {
                    p.head_pitch += 0.41 * happy;
                    p.head.z += 3. * happy;
                } else if self.zone == Zone::Belly {
                    p.roll_x = side * 0.84 * happy;
                    p.head_roll -= side * 0.48 * happy;
                    p.fl += vec3(11., 0., 11. + 5. * swing) * happy;
                    p.fr += vec3(11., 0., 11. - 5. * swing) * happy;
                }
            }
        }
    }
}

impl Pose {
    pub(super) fn follow_head(&mut self, velocity: &Self, turn: f32) {
        // Motion of the soft extremities is measured relative to the
        // skull. Limit inertia during a sharp turn or an interrupted roll.
        let yaw = velocity.head_yaw + 0.5 * turn;
        self.ruff += vec3(
            (-0.012 * velocity.head.y - 0.14 * yaw).clamp(-1.62, 1.62),
            (-0.012 * velocity.head.z - 0.17 * velocity.head_pitch).clamp(-1.48, 1.48),
            (-0.009 * velocity.head_roll).clamp(-0.082, 0.082),
        );
        self.ear_back -= (velocity.head_pitch * 0.038).clamp(-0.14, 0.14);
        self.ear_tilt += (velocity.head_roll * 0.024 + yaw * 0.023).clamp(-0.18, 0.18);
    }

    fn stand(time: f32) -> Self {
        let breath = sin(time * 2.44 + 0.14 * sin(time * 1.12));
        Self {
            hip: vec3(-18., 0., 30.8),
            chest: vec3(11., 0., 31.7 + 0.42 * breath),
            head: vec3(24.5, 0., 60.9 + 0.74 * breath),
            fl: vec3(13., 8.4, 5.6),
            fr: vec3(13., -8.4, 5.6),
            hl: vec3(-21., 8.6, 5.6),
            hr: vec3(-21., -8.6, 5.6),
            hip_r: 15.2,
            chest_r: 15.,
            head_pitch: 0.24,
            tail_base: vec3(-10., 0., 4.45),
            tail_up: 1.40 + 0.052 * sin(1.8 * time),
            tail_wave: 0.082 + 0.063 * sin(time * 2.3),
            tail_side: 0.18 * sin(3.7 * time + 0.24 * sin(2.1 * time)),
            eye_open: 1.,
            ..Self::default()
        }
    }

    fn bark(&mut self, k: f32) {
        self.mouth = k;
        self.chest.z += 2.5 * k;
        self.head += vec3(3.5, 0., 3.4) * k;
        self.head_pitch += 0.21 * k;
        self.ear_back += 0.28 * k;
    }

    fn pant(&mut self, time: f32, amount: f32) {
        // Five regular exhales follow the first soft attack in pant.wav.
        let breath = sin(TAU * (time - 0.012) / 0.30 + 0.116 * sin(time * 3.1)) * amount;
        self.tongue = 0.97 * amount + 0.125 * breath;
        self.mouth = self.mouth.max(0.96 * amount + 0.098 * breath);
        self.head.z += 0.45 * breath;
    }

    fn sit_dog(&mut self, time: f32, side: f32) {
        let breath = sin(time * 2.18);
        self.hip = vec3(-11., 0., 16.);
        self.chest = vec3(6., 0., 34.5 + 0.55 * breath);
        self.head = vec3(14., 0., 61.4 + 0.76 * breath);
        self.hip_r = 17.;
        self.fl = vec3(16., 7.6, 5.6);
        self.fr = vec3(16., -7.6, 5.6);
        self.hl = vec3(-4., 13., 5.6);
        self.hr = vec3(-4., -13., 5.6);
        self.tail_base = vec3(-13., 0., -7.);
        self.tail_up = 0.23;
        self.tail_side = 0.51 * side;
    }

    fn lie_down(&mut self, time: f32, side: f32) {
        let breath = sin(time * 1.68);
        self.hip = vec3(-13., 0., 15. + 0.5 * breath);
        self.chest = vec3(9., 0., 14.5 + 0.42 * breath);
        self.head = vec3(21., 0., 29. + 0.52 * breath);
        self.head_pitch = 0.12;
        self.fl = vec3(35., 12., 5.6);
        self.fr = vec3(34., -12., 5.6);
        self.hl = vec3(-12., 12., 5.6);
        self.hr = vec3(-12., -12., 5.6);
        self.ear_back = 0.36;
        self.tail_base = vec3(-13., 0., -8.);
        self.tail_up = 0.02;
        self.tail_side = 0.62 * side;
        self.tail_wave = 0.018;
    }

    fn roll_over(&mut self, t: f32, down: f32, angle: f32, face: f32) {
        let (s, c) = (sin(angle), cos(angle));
        let back = (1. - c) * 0.5;
        let kick = back * sin(9. * t);
        self.roll_x = angle;
        // The rig rotates around z = 23. Express gravity in the dog's
        // frame so the ribcage stays low and the muzzle clears the floor.
        let up = vec3(0., s, c);
        let spine = vec3(0., 0., 23.) - up * 6.5;
        self.hip = self.hip.lerp(spine - vec3(18., 0., 0.), down);
        self.chest = self.chest.lerp(spine + vec3(6., 0., 0.), down);
        self.head = self.head.lerp(vec3(33., 0., 23.) + up * 6., down);
        // Turn the muzzle towards the viewer while the ears fold back.
        self.head_yaw = 0.61 * face * c + 0.20 * s;
        self.head_pitch = 0.20 * c - 0.61 * face * s;
        self.head_roll = 0.19 * s + 0.12 * kick;
        self.ear_back = 0.14 * down + 0.42 * back;
        self.tuck = 0.21 * back;
        self.pant(t, 0.73 * down);
        self.tail_base = self.tail_base.lerp(vec3(-12., 0., -3.), down);
        self.tail_up *= 1. - down;
        self.tail_wave = 0.16;
        // Fold the forepaws over the chest. Stagger the back feet to
        // keep the pads readable even when looking along the spine.
        self.fl = self.fl.lerp(vec3(32., 11., 5.6), down) + vec3(-28. * back, 0., back + 4. * kick);
        self.fr =
            self.fr.lerp(vec3(31., -11., 5.6), down) + vec3(-27. * back, 0., back - 4. * kick);
        self.hl =
            self.hl.lerp(vec3(-14., 10., 5.6), down) + vec3(2. * back, 0., -2. * back - 3. * kick);
        self.hr =
            self.hr.lerp(vec3(-14., -10., 5.6), down) + vec3(2. * back, 0., -2. * back + 3. * kick);
    }

    fn bow_dog(&mut self, k: f32) {
        self.hip += vec3(-2., 0., 5.) * k;
        self.chest += vec3(4., 0., -13.5) * k;
        self.head += vec3(3., 0., -26.) * k;
        self.head_pitch -= 0.10 * k;
        self.fl += vec3(22., 2., 0.) * k;
        self.fr += vec3(21., -2., 0.) * k;
        self.tail_up += 0.13 * k;
    }

    fn stride(&mut self, phase: f32, running: bool) {
        // The spring can soften the weight of the shoulders. The sole,
        // however, should hold a fixed spot on the floor throughout stance.
        let (stride, contact, height) = if running {
            (DogGait::GALLOP, 0.31, 14.5)
        } else {
            (DogGait::WALK, 0.575, 8.15)
        };
        let offsets = if running {
            [0., 0.115, 0.50, 0.615]
        } else {
            [0., 0.50, 0.64, 0.14]
        };
        let mut pitch = Vec4::ZERO;
        for (i, paw) in [&mut self.fl, &mut self.fr, &mut self.hl, &mut self.hr]
            .into_iter()
            .enumerate()
        {
            let t = (phase + offsets[i]).rem_euclid(1.);
            let swing = ((t - contact) / (1. - contact)).max(0.);
            // A Hermite return arc has the same backwards velocity on
            // both sides of touchdown. Roll off the toes, then reach out.
            let arc = sin(PI * swing).powi(2);
            let lift = arc * (1. + 0.22 * cos(PI * swing));
            let side = paw.y.signum();
            paw.x += stride * (contact * 0.5 - t + smooth(swing));
            paw.y += side * 1.3 * arc;
            paw.z += height * lift * if i < 2 { 1. } else { 0.86 };
            pitch[i] = -0.67 * sin(TAU * swing) * arc;
        }
        self.toe_pitch = pitch;
        let angle = TAU * phase;
        let sway = sin(angle);
        let bob = sin(2. * angle);
        if running {
            // The back flexes as the hindquarters gather and extend.
            let flex = sin(angle + 1.13);
            self.hip += vec3(3.05 * flex, 0.86 * sway, 3.4 * sway);
            self.chest += vec3(-2.36 * flex, -0.72 * sway, -3.05 * sway);
            self.head += vec3(4. - 1.8 * flex, 0., -7.4 - 2.9 * sin(angle - 0.38));
            self.head_pitch = 0.152 + 0.074 * flex;
            self.tail_up = 0.69 + 0.19 * sin(angle - 0.61);
            self.ear_back = 0.38 + 0.19 * sin(angle - 1.14);
            self.ear_tilt = 0.064 * bob;
        } else {
            self.hip += vec3(0., 1.46 * sway, 1.49 * bob);
            self.chest += vec3(0., -1.25 * sway, 1.31 * sin(2. * angle - 0.48));
            self.head += vec3(
                1.26 * bob,
                -1.28 * sway,
                -3.75 + 1.53 * sin(2. * angle - 1.05),
            );
            self.head_roll = 0.059 * sway;
            self.head_pitch = 0.178 + 0.041 * sin(2. * angle - 0.38);
            self.ear_back = 0.035 + 0.078 * sin(2. * angle - 1.61);
            self.tail_up = 1.26 + 0.086 * bob;
        }
        self.tail_side = 0.27 * sin(angle - 0.4);
        self.tail_wave = if running { 0.098 } else { 0.15 };
    }

    pub(super) fn plant_paws(&mut self, v: &mut Self, goal: &Self, gait: DogGait) {
        // Cross-fade out of the launch pose, then sample the path
        // directly to avoid a frame-rate-dependent drag on planted paws.
        let k = smooth(gait.elapsed / 0.174);
        for (paw, velocity, target) in [
            (&mut self.fl, &mut v.fl, goal.fl),
            (&mut self.fr, &mut v.fr, goal.fr),
            (&mut self.hl, &mut v.hl, goal.hl),
            (&mut self.hr, &mut v.hr, goal.hr),
        ] {
            *paw = paw.lerp(target, k);
            *velocity *= 1. - k;
        }
        self.toe_pitch = self.toe_pitch.lerp(goal.toe_pitch, k);
        v.toe_pitch *= 1. - k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        behavior::Pet,
        config::{Mode, Settings},
        physics::World,
        rig::{Rig, WESTIE_HEADING},
    };

    fn dog(action: Action, t: f32) -> Pose {
        Rig::still(action, t, WESTIE_HEADING)
            .with_appearance(Appearance::Westie)
            .pose
    }

    fn westie() -> Pet {
        let mut pet = Pet::new(
            World {
                width: 2000.,
                height: 600.,
            },
            1000.,
            Mode::Stay,
            19,
        );
        pet.set_appearance(Appearance::Westie);
        pet
    }

    #[test]
    fn planted_paws_hold_their_world_position_even_with_uneven_steps() {
        use crate::{
            behavior::{RUN_SPEED, WALK_SPEED},
            rig::DEFAULT_SCALE,
        };
        for (action, speed) in [
            (Action::Walk, WALK_SPEED),
            (Action::Run, RUN_SPEED),
            (Action::Fetch(Retrieve::Carry), Retrieve::SPEED),
        ] {
            for fps in [20, 30, 60, 120] {
                for sign in [-1., 1.] {
                    let dt = 1. / fps as f32;
                    let mut pet = westie();
                    pet.action = action;
                    pet.direction = sign;
                    let heading = if sign > 0. { 0. } else { -PI };
                    let mut rig =
                        Rig::still(action, 0., heading).with_appearance(Appearance::Westie);
                    let mut support = [None; 4];
                    let mut plants = [0; 4];
                    for tick in 1..=2 * fps {
                        pet.elapsed += dt;
                        pet.age += dt;
                        // Stationary ticks alternate with slightly longer
                        // steps, independent of the display's refresh rate.
                        if tick % 6 != 0
                            && DogGait::travel(action, pet.elapsed).unwrap().elapsed > 0.
                        {
                            pet.body.x += sign * speed * dt * 1.09;
                        }
                        rig.update(&pet, dt);
                        if pet.elapsed < 0.7 {
                            continue;
                        }
                        let p = rig.pose;
                        for (i, foot) in [p.fl, p.fr, p.hl, p.hr].into_iter().enumerate() {
                            let x = pet.body.x + sign * foot.x * DEFAULT_SCALE;
                            if foot.z == 5.6 {
                                if let Some(last) = support[i] {
                                    let slide: f32 = x - last;
                                    assert!(
                                        slide.abs() < 0.001,
                                        "{action:?} {fps} Hz paw {i}: {slide}"
                                    );
                                    plants[i] += 1;
                                }
                                assert!(p.toe_pitch[i].abs() < 1e-5);
                                support[i] = Some(x);
                            } else {
                                support[i] = None;
                            }
                        }
                    }
                    assert!(
                        plants.iter().all(|&n| n >= 1),
                        "{action:?} {fps} Hz: {plants:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn eyes_lead_the_turn_and_the_ruff_settles_afterwards() {
        let mut pet = westie();
        pet.action = Action::Watch;
        pet.gaze = [1., -0.5];
        let mut rig =
            Rig::still(Action::Watch, 0., WESTIE_HEADING).with_appearance(Appearance::Westie);
        let before = rig.pose.head_yaw;
        let mut peak = 0f32;
        for tick in 0..105 {
            if tick == 30 {
                pet.gaze = [0., 0.];
            }
            pet.age += 1. / 60.;
            pet.elapsed += 1. / 60.;
            rig.update(&pet, 1. / 60.);
            if tick == 2 {
                let p = rig.pose;
                assert!(p.focus.y > 0.2 && p.focus.x > 0.5);
                assert!((p.head_yaw - before) / 0.42 < p.focus.x * 0.7);
            }
            peak = peak.max(rig.pose.ruff.x.abs());
        }
        assert!((0.2..1.65).contains(&peak), "{peak}");
        assert!(rig.pose.ruff.x.abs() < 0.02);
        assert!(rig.pose.focus.length() < 0.01);
    }

    #[test]
    fn interrupting_a_wag_does_not_teleport_the_tail_to_the_idle_phase() {
        for offset in [0.1, 0.8, 1.42, 1.93, 7.56] {
            let mut pet = westie();
            pet.action = Action::Dog(Trick::Wag);
            pet.age = offset;
            let mut rig = Rig::still(pet.action, 0., WESTIE_HEADING);
            let dt = 1. / 60.;
            let mut speeds = Vec::new();
            let mut prev = rig.pose.wag;
            for i in 0..85 {
                if i == 36 {
                    pet.action = Action::Watch;
                    pet.elapsed = 0.;
                }
                pet.elapsed += dt;
                pet.age += dt;
                rig.update(&pet, dt);
                let next = rig.pose.wag;
                speeds.push((next - prev).length());
                if i == 31 {
                    assert!(next.length() > 0.52);
                }
                prev = next;
            }
            assert!(
                speeds[35..49].iter().all(|&s| s < 0.31),
                "{:?}",
                &speeds[35..49]
            );
            assert!(prev.length() < 0.18);
        }
    }

    #[test]
    fn breathing_and_scenting_follow_their_recorded_beats() {
        for (trick, peaks) in [
            (Trick::Sniff, [0.48, 0.74, 0.90, 1.12, 1.28]),
            (Trick::Wag, [0.42, 0.72, 1.02, 1.32, 1.62]),
        ] {
            let mut pet = westie();
            pet.action = Action::Dog(trick);
            let mut rig =
                Rig::still(Action::Watch, 0., WESTIE_HEADING).with_appearance(Appearance::Westie);
            for fps in [30, 60] {
                pet.elapsed = 0.;
                let mut signal = Vec::new();
                let dt = 1. / fps as f32;
                for tick in 0..fps * 2 {
                    pet.elapsed = tick as f32 * dt;
                    pet.age += dt;
                    rig.update(&pet, dt);
                    signal.push(if trick == Trick::Sniff {
                        -rig.pose.head_pitch
                    } else {
                        rig.pose.tongue
                    });
                }
                for peak in peaks {
                    let crest = (1..signal.len() - 1)
                        .filter(|&i| signal[i] > signal[i - 1] && signal[i] >= signal[i + 1])
                        .map(|i| (i as f32 * dt - peak).abs())
                        .fold(f32::INFINITY, f32::min);
                    assert!(
                        crest <= 0.055,
                        "{trick:?} at {peak}s, {fps} Hz: gap {crest}"
                    );
                }
            }
        }
    }

    #[test]
    fn greeting_offers_one_foot_but_rest_and_rolling_do_not_keep_the_pad_rotated() {
        let watch = dog(Action::Watch, 0.);
        assert!(watch.fr.z > watch.fl.z + 8.);
        let relaxed = dog(Action::Watch, 2.);
        assert_eq!(relaxed.fr.z, relaxed.fl.z);
        let paw = dog(Action::Dog(Trick::Paw), 0.85);
        assert!(paw.fr.z > 24. && paw.fl.z < 6. && paw.paw_turn > 0.9);
        let other = Rig::still(Action::Dog(Trick::Paw), 0.85, -PI - WESTIE_HEADING).pose;
        assert!(other.fl.z > 24. && other.fr.z < 6. && other.paw_turn < -0.9);
        for action in [Action::Roll, Action::Walk, Action::Run, Action::Sleep] {
            assert_eq!(dog(action, 0.61).paw_turn, 0.);
        }
    }

    #[test]
    fn nose_drops_digging_feet_alternate_and_shaking_stays_planted() {
        use Action::Dog;
        let stand = dog(Dog(Trick::Shake), 0.);
        let sniff = dog(Dog(Trick::Sniff), 0.8);
        assert!(stand.head.z - sniff.head.z > 20. && sniff.head_pitch < -0.45);
        let first = dog(Dog(Trick::Dig), 0.38);
        let second = dog(Dog(Trick::Dig), 0.61);
        assert!(first.fl.x > first.fr.x + 20. && second.fr.x > second.fl.x + 20.);
        let mut swing = [0f32; 2];
        for i in 0..60 {
            let p = dog(Dog(Trick::Shake), i as f32 / 60.);
            assert_eq!(
                [p.fl, p.fr, p.hl, p.hr],
                [stand.fl, stand.fr, stand.hl, stand.hr]
            );
            swing = [swing[0].min(p.head_roll), swing[1].max(p.head_roll)];
        }
        assert!(swing[0] < -0.5 && swing[1] > 0.5);
    }

    #[test]
    fn rollover_crosses_the_back_once_and_stands_up_in_both_directions() {
        let settings = Settings {
            mode: Mode::Stay,
            appearance: Appearance::Westie,
            ..Settings::default()
        };
        for fps in [20, 30, 60] {
            for direction in [1., -1.] {
                let dt = 1. / fps as f32;
                let world = World {
                    width: 960.,
                    height: 500.,
                };
                let mut pet = Pet::new(world, 480., settings.mode, 1);
                let mut rig = Rig::still(Action::Watch, 0., -FRAC_PI_2 - direction * 0.8)
                    .with_appearance(Appearance::Westie);
                for _ in 0..fps {
                    pet.tick(dt, &settings, None);
                    rig.update(&pet, dt);
                }
                pet.roll();
                let mut sweep = 0.;
                let mut low = f32::MAX;
                for _ in 0..2 * fps {
                    let previous = rig.pose.roll_x;
                    pet.tick(dt, &settings, None);
                    rig.update(&pet, dt);
                    let p = &rig.pose;
                    let delta = wrap(p.roll_x - previous);
                    assert!(delta.abs() < 12. * dt);
                    sweep += delta;
                    if cos(p.roll_x) < -0.85 {
                        assert!(p.fl.x > p.hl.x + 10. && p.fr.x > p.hr.x + 10.);
                        low = low.min(p.chest.z);
                    }
                }
                assert!((sweep - direction * TAU).abs() < 0.01);
                assert!(low < 32. && rig.pose.head.z > 55.);
                assert!(rig.pose.roll_x.abs() < 0.01);
            }
        }
    }

    #[test]
    fn both_play_barks_open_the_jaw_in_time_after_spring_damping() {
        let settings = Settings {
            mode: Mode::Stay,
            appearance: Appearance::Westie,
            ..Default::default()
        };
        let mut pet = Pet::new(
            World {
                width: 1000.,
                height: 600.,
            },
            500.,
            Mode::Stay,
            9,
        );
        let mut rig = Rig::default();
        for _ in 0..60 {
            pet.tick(1. / 60., &settings, None);
            rig.update(&pet, 1. / 60.);
        }
        pet.perform(Trick::Bow);
        let mut mouth = vec![];
        for _ in 0..60 {
            pet.tick(1. / 60., &settings, None);
            rig.update(&pet, 1. / 60.);
            mouth.push(rig.pose.mouth);
        }
        // Two peaks 0.19 and 0.45 s into play-bark.wav, queued at 0.29 s.
        assert!(
            mouth[28] > 0.8 && mouth[36] < 0.20 && mouth[43] > 0.8,
            "{mouth:?}"
        );
    }
}
