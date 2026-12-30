//! Canine joint targets. Distances are in rig units, forward / left / up.
//! Step phases follow travelled distance. A trick uses its own elapsed time
//! so a tap always starts at the same point in its sound and movement.
use super::*;
use crate::behavior::Retrieve;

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
                p.head_pitch = 0.26;
                if self.action == Watch {
                    // Briefly offer the far paw, keeping the nearer one planted.
                    let stance = cos(self.heading);
                    p.hr.x -= 3.5 * stance;
                    p.hl.x += 3.5 * stance;
                    let weight = stance.abs() * smooth((cos(time * 0.86) - 0.69) / 0.26);
                    let paw = if side > 0. { &mut p.fr } else { &mut p.fl };
                    *paw += vec3(17., -side * 1.5, 14.) * weight;
                    p.chest.y += side * 1.35 * weight;
                    let open = 1. - 0.95 * smooth((-cos(time * 0.86) - 0.12) / 0.45);
                    p.pant(time, 0.87 * open);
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
        if matches!(self.action, Watch | Sit | Tilt | Loaf | Drape) {
            p.head_yaw += self.gaze[0] * 0.42;
            p.head_pitch -= self.gaze[1] * 0.26;
        }
        if matches!(self.action, Watch | Sit | Walk | Loaf | Drape | Peek) {
            if self.blink {
                p.eye_open = 0.;
            }
            if self.twitch {
                p.ear_tilt += side * 0.26;
            }
        }
        p
    }

    fn trick(self, p: &mut Pose, trick: Trick, side: f32, face: f32) {
        let t = self.elapsed;
        p.head_yaw = face * 0.79;
        match trick {
            Trick::Bark => {
                p.bark(envelope(t, 0.0, 0.10, 0.16, 0.32));
                p.head_roll = side * 0.13 * envelope(t, 0.14, 0.34, 0.68, 1.05);
                p.tail_wave = 0.53;
            }
            Trick::Listen => {
                let cock =
                    envelope(t, 0., 0.26, 0.84, 1.16) - 0.56 * envelope(t, 0.94, 1.21, 1.42, 1.71);
                p.head_roll = side * 0.46 * cock;
                p.head.y -= side * 3.6 * cock;
                p.head.x += 2.6 * cock;
                p.head_pitch = 0.32;
                p.ear_tilt = 0.26 * side * cock;
                p.ear_back = 0.18 * cock.abs();
                p.tail_wave = 0.09;
            }
            Trick::Paw => {
                p.sit_dog(self.time, side);
                let lift = envelope(t, 0.10, 0.48, 1.32, 1.75);
                p.chest.y += side * 3. * lift;
                p.head_yaw = 0.84 * face;
                p.head_roll = -0.19 * side * lift;
                let paw = if side > 0. { &mut p.fr } else { &mut p.fl };
                *paw += vec3(27., -6. * side, 23. + 2. * sin(10. * t)) * lift;
                p.paw_turn = side * lift;
                p.bark(0.83 * envelope(t, 0.41, 0.51, 0.57, 0.71));
                p.pant(t, 0.74 * envelope(t, 0.60, 0.85, 1.43, 1.78));
                p.tail_wave = 0.37;
            }
            Trick::Bow => {
                let invite = envelope(t, 0., 0.35, 1.14, 1.52);
                p.bow_dog(invite);
                p.head.z += 4.5 * invite;
                p.fl += vec3(6., 3., 0.) * invite;
                p.fr += vec3(6., -3., 0.) * invite;
                p.head_yaw = face * 0.61;
                p.hip.y = 3. * invite * sin(14.2 * t);
                p.tail_wave = 0.63;
                p.bark(envelope(t, 0.32, 0.42, 0.47, 0.57) + envelope(t, 0.58, 0.68, 0.74, 0.92));
                p.pant(t, 0.88 * envelope(t, 0.85, 1.1, 1.38, 1.76));
            }
            Trick::Sniff => {
                let down = envelope(t, 0., 0.39, 1.48, 1.92);
                let sniff = down * sin((t - 0.33) * TAU * 4.65);
                let sweep = sin((t - 0.37) * 5.);
                p.head += vec3(
                    5.8 * down + 1.4 * sniff,
                    5. * sweep * down,
                    -27.5 * down - 1.2 * sniff,
                );
                p.chest += vec3(4., 0., -7.1) * down;
                p.head_yaw += (0.22 * sweep - 0.23 * face) * down;
                p.head_pitch -= 0.66 * down + 0.045 * sniff;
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
                p.ear_tilt = 0.38 * wave(0.081);
                p.chest.y = 4.2 * wave(0.095);
                p.hip.y = 3.3 * wave(0.16);
                p.tail_side = 0.66 * wave(0.22);
                p.tail_wave = 0.08;
            }
            Trick::Wag => {
                let happy = envelope(t, 0., 0.19, 1.69, 2.13);
                let swing = sin(t * 13.6) * happy;
                p.hip.y += 4.5 * swing;
                p.chest.y -= 2. * swing;
                p.head_roll = side * 0.21 * happy + 0.06 * swing;
                p.head.z += 2. * swing.abs();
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
    fn stand(time: f32) -> Self {
        let breath = sin(time * 2.44);
        Self {
            hip: vec3(-18., 0., 30.8),
            chest: vec3(11., 0., 31.7 + 0.42 * breath),
            head: vec3(24.5, 0., 60. + 0.74 * breath),
            fl: vec3(13., 8.4, 5.6),
            fr: vec3(13., -8.4, 5.6),
            hl: vec3(-21., 8.6, 5.6),
            hr: vec3(-21., -8.6, 5.6),
            hip_r: 15.2,
            chest_r: 15.,
            head_pitch: 0.24,
            tail_base: vec3(-11., 0., 7.),
            tail_up: 1.29 + 0.052 * sin(1.8 * time),
            tail_wave: 0.098,
            tail_side: 0.19 * sin(3.7 * time),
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
        let breath = sin(time * 20.4 - 1.1) * amount;
        self.tongue = amount + 0.09 * breath;
        self.mouth = self.mouth.max(amount + 0.067 * breath);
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
        // During ground contact a foot travels backwards at desktop speed.
        // At a walk the hind foot leads the opposite forefoot. At a gallop
        // the forefeet land close together, followed by the hind pair.
        let (stride, contact, lift) = if running {
            (106., 0.32, 13.)
        } else {
            (55., 0.57, 8.2)
        };
        let step = |offset: f32| {
            let t = (phase + offset).rem_euclid(1.);
            let swing = ((t - contact) / (1. - contact)).max(0.);
            let x = 0.5 - (t / contact).min(1.) + smooth(swing);
            vec3(x * contact * stride, 0., lift * sin(PI * swing))
        };
        self.fl += step(0.);
        self.fr += step(if running { 0.09 } else { 0.50 });
        self.hl += step(if running { 0.51 } else { 0.62 });
        self.hr += step(if running { 0.60 } else { 0.12 });
        let angle = TAU * phase;
        let bob = sin(2. * angle);
        let sway = sin(angle);
        if running {
            self.hip += vec3(2. * sway, 0., 3.2 * sway);
            self.chest += vec3(-2. * sway, 0., -2.7 * sway);
            self.head += vec3(4., 0., -8. - 3. * sway);
            self.lift = 4.2 * (-bob).max(0.);
            self.tail_up = 0.66 + 0.16 * sway;
            self.ear_back = 0.34 + 0.14 * bob;
        } else {
            self.hip += vec3(0., 1.3 * sway, 1.5 * bob);
            self.chest += vec3(0., -1.1 * sway, 1.2 * bob);
            self.head += vec3(1.2 * bob, 0., -4. + 1.8 * sin(2. * angle - 0.55));
            self.head_roll = 0.058 * sway;
            self.tail_up = 1.27 + 0.083 * bob;
        }
        self.head_pitch = 0.16;
        self.tail_side = 0.28 * sway;
        self.tail_wave = 0.15;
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
