use super::{Joint, Model, Surface, mesh::cubic};
use crate::rig::Rig;
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{PI, TAU};

const FACE: Vec3 = vec3(38., 32.5, 33.);

impl Model {
    pub(super) fn build_kitten(&mut self, r: &Rig, orbit: f32) {
        let w = r.walking;
        let sleep = r.nap;
        let stretch = r.stretch;
        let held = r.held;
        let breath = (2.15 * r.age).sin();
        let rise = w * (2.3 + 2.6 * r.running) * r.phase.sin().abs();
        let yaw = (-0.48 + 0.2 * r.head[0]) * (1. - w) + w * r.side * 1.39;
        let reach = r.bat * r.side;
        let rotation = Quat::from_rotation_x(0.34)
            * Quat::from_rotation_y(yaw + orbit + 0.55 * reach)
            * Quat::from_rotation_z(-r.roll);
        let root = Joint::new(Vec3::ZERO, rotation);
        let chest_y = 32. + rise - 10. * sleep - 4. * r.squat + 0.8 * breath - 1.5 * r.running;
        let chest = root
            .at(vec3(0., chest_y, -4. + 4. * w))
            .rotate(Quat::from_rotation_x(
                0.12 + 1.27 * w + 0.95 * sleep + 0.86 * stretch - 0.24 * r.pitch,
            ));
        self.params.body = chest.center.extend(26.).to_array();
        self.mesh.oval(
            chest,
            vec3(
                25. + sleep * 3. - 3. * w,
                32. + w * 5. + held * 3. + 3. * sleep,
                24. + 1.4 * breath - 4. * w - 4. * sleep,
            ),
            Surface::Chest,
            17,
        );
        self.tail(r, root);
        for sign in [-1., 1.] {
            self.legs(r, root, sign, chest_y);
        }

        let neck = vec3(
            1.6 * r.head[0] + 2.4 * reach,
            78. + rise + 1.1 * breath
                - 16. * w
                - 4. * r.running
                - 42. * sleep
                - 32. * stretch
                - 8. * r.squat
                + 6. * held
                + 2. * r.happy,
            10. + 19. * w + 15. * sleep + 21. * stretch + 4. * r.bat - 6. * held,
        );
        let nod = 0.075 * r.happy * (r.age * 5.).cos();
        let turn = 0.22 * (1. - w) + 0.31 * r.head[0] - w * r.side * 0.22;
        let pitch = -0.21 + 0.26 * r.head[1] - 0.22 * r.pitch + 0.22 * sleep + 0.38 * stretch + nod;
        let tilt = -0.075 * r.head[0] + 0.13 * r.happy * (r.age * 4.).sin() - 0.1 * sleep;
        let head = root.at(neck).rotate(
            Quat::from_rotation_y(turn)
                * Quat::from_rotation_x(pitch)
                * Quat::from_rotation_z(tilt),
        );
        self.params.head = head.center.extend(34.).to_array();
        self.params.eyes = [r.eyes[0], -r.eyes[1], f32::from(r.golden), r.happy];
        self.mesh.oval(head, FACE, Surface::Head, 24);
        self.face(head, r);
    }

    fn face(&mut self, head: Joint, r: &Rig) {
        let blink = ((r.age.rem_euclid(4.6) - 2.3).abs() * 9.5).min(1.);
        let open = blink * (1. - r.nap) * (1. - r.happy);
        for side in [-1., 1.] {
            let twitch =
                (1. - ((r.age.rem_euclid(5.6) - 3.4 + 0.09 * side).abs() * 6.).min(1.)) * 0.22;
            let fold = twitch + 0.24 * r.air + 0.55 * r.nap + 0.22 * r.held + 0.33 * r.running;
            let ear = head.at(vec3(19.8 * side, 17., 0.)).rotate(
                Quat::from_rotation_y(side * 0.16)
                    * Quat::from_rotation_z(-side * fold)
                    * Quat::from_rotation_x(-0.15 - 0.38 * r.running),
            );
            self.mesh.ear(ear, side);
            let x = 15.6 * side;
            if open > 0.22 {
                let joint = head
                    .at(vec3(x, 0.6, 29.7))
                    .rotate(Quat::from_rotation_y(0.39 * side));
                self.mesh.oval(
                    joint,
                    vec3(8.7, 9.6 * open, 4.35 * open + 0.4),
                    Surface::Eye,
                    14,
                );
            } else {
                let points: [_; 13] = std::array::from_fn(|i| {
                    let a = i as f32 / 6. - 1.;
                    let y = 0.8 + (1. - a * a) * (3.2 * r.happy - 2.45 * r.nap);
                    let pos = face_point(x + a * 7.3, y);
                    (pos, 1.23 - 0.64 * a * a)
                });
                self.mesh.stroke(head, &points, Surface::Lid, 10);
            }
            // A sculpted muzzle line follows the cheek, including in profile.
            if r.mew <= 0.09 {
                let points: [_; 11] = std::array::from_fn(|i| {
                    let t = i as f32 / 10.;
                    (
                        face_point(side * 5.9 * t, -9.4 - 1.6 * (PI * t).sin() + 0.35 * t),
                        0.72 - t * 0.23,
                    )
                });
                self.mesh.stroke(head, &points, Surface::Mouth, 8);
            }
        }
        if r.mew > 0.09 {
            let mouth = head
                .at(face_point(0., -11.))
                .rotate(Quat::from_rotation_x(0.32));
            self.mesh
                .oval(mouth, vec3(4.65, 4.9 * r.mew, 1.25), Surface::Mouth, 10);
            self.mesh.oval(
                mouth.at(vec3(0., -2. * r.mew, 1.)),
                vec3(3.25, 2.3 * r.mew, 0.65),
                Surface::Tongue,
                9,
            );
        }
        self.mesh.oval(
            head.at(face_point(0., -7.)),
            vec3(2.8, 1.95, 1.6),
            Surface::Nose,
            10,
        );
    }

    fn legs(&mut self, r: &Rig, root: Joint, side: f32, height: f32) {
        let w = r.walking;
        let nap = r.nap;
        let hang = r.held;
        let stretch = r.stretch;
        let airborne = r.air;
        let relaxed = (1. - w) * (1. - hang) * (1. - airborne);
        let hip = vec3(15.5 * side, height - 4., -14. - 4. * w);
        let haunch = vec3(
            side * (18. - 4. * w),
            15.5 + 7. * w + 6. * hang - 2. * nap + stretch * 9.,
            -10. - 9. * w - 9. * stretch,
        );
        self.mesh.oval(
            root.at(haunch),
            vec3(10. + 4.7 * relaxed, 14.5 - 3. * nap, 12. + 4. * relaxed),
            Surface::Coat,
            12,
        );
        for front in [false, true] {
            let lead = if front { 1. } else { -1. };
            let angle = r.phase + if front == (side > 0.) { 0. } else { PI };
            let swing = angle.sin();
            // Stance covers half of the ground stride. A lifted paw comes
            // forward on the opposite half, diagonally paired with its hind paw.
            let z = if swing <= 0. {
                16. * (2. * (angle.rem_euclid(TAU) - PI) / PI - 1.)
            } else {
                16. * angle.cos()
            };
            let lift = swing.max(0.) * (11. + 6. * r.running);
            let bat = if front && side * r.side > 0. {
                r.bat
            } else {
                0.
            };
            let rest = if front {
                vec3(12.5 * side, 6.3, 19.)
            } else {
                vec3(22. * side, 6.3, 1.)
            };
            let walking = vec3(12.9 * side, 6.3 + lift, lead * 19. + z);
            let held = vec3(
                side * (13. - lead * 2.),
                if front { 10. } else { -7. },
                lead * 13. + 4.,
            );
            let mut paw = rest.lerp(walking, w).lerp(held, hang);
            paw += if front {
                vec3(
                    side * 3. * stretch + side * 8. * bat,
                    4. * airborne + 17. * bat + 6. * hang * side,
                    17. * stretch + 14. * nap + 21. * bat + 12. * airborne,
                )
            } else {
                vec3(
                    -side * stretch * 7.,
                    6. * airborne,
                    -27. * stretch - 8. * airborne - 4. * nap,
                )
            };
            let attach = if front {
                vec3(
                    side * 13.,
                    height + 4. - 8. * stretch,
                    9. + 9. * w + 8. * stretch,
                )
            } else {
                hip
            };
            let joint = attach.lerp(paw, 0.54)
                + vec3(
                    1.2 * side,
                    2. * bat + airborne * 4.,
                    -lead * (3. + 4. * w + 4. * airborne),
                );
            let path: [_; 7] = std::array::from_fn(|i| {
                let t = i as f32 / 6.;
                (
                    attach.lerp(joint, t).lerp(joint.lerp(paw, t), t),
                    8.9 - 2.1 * t - 0.4 * w,
                )
            });
            self.mesh.stroke(root, &path, Surface::Coat, 16);
            let foot = root.at(paw).rotate(Quat::from_rotation_x(
                -bat * 0.93 + hang * 0.65 - airborne * 0.49,
            ));
            self.mesh
                .oval(foot, vec3(8.45, 6.55, 10.), Surface::Paw, 11);
            if r.roll != 0. || hang + airborne + bat > 0.01 {
                self.mesh.oval(
                    foot.at(vec3(0., -5.85, 0.)),
                    vec3(3.7, 1.1, 3.2),
                    Surface::Pad,
                    7,
                );
                for n in [-1., 0., 1.] {
                    self.mesh.oval(
                        foot.at(vec3(n * 3.4, -5.2 + n.abs() * 0.45, 5.)),
                        vec3(1.36, 1., 1.6),
                        Surface::Pad,
                        5,
                    );
                }
            }
        }
    }

    fn tail(&mut self, r: &Rig, root: Joint) {
        let w = r.walking;
        let nap = r.nap;
        let hang = r.held;
        let wave = (r.age * 2.).sin();
        let base = vec3(0., 23. + w * 9. + 9. * hang, -22. - w * 7.);
        let path: [_; 33] = std::array::from_fn(|i| {
            let t = i as f32 / 32.;
            let rest = cubic(
                [
                    base,
                    vec3(40., -10., -34.),
                    vec3(75. + wave * 11., 37., -22.),
                    vec3(42. + wave * 15., 75. + 6. * wave, -37.),
                ],
                t,
            );
            let moving = cubic(
                [
                    base,
                    vec3(0., 34., -54.),
                    vec3(5., 88., -42. - 10. * r.running),
                    vec3(8., 83. + 6. * wave, -63.),
                ],
                t,
            );
            let tuck = cubic(
                [
                    base,
                    vec3(46., 0., -30.),
                    vec3(63., 8., 31.),
                    vec3(14., 7., 38.),
                ],
                t,
            );
            let dangling = cubic(
                [
                    base,
                    vec3(27., 8., -42.),
                    vec3(53., 12., -20.),
                    vec3(49. + wave * 9., 48., -12.),
                ],
                t,
            );
            let mut p = rest.lerp(moving, w).lerp(tuck, nap).lerp(dangling, hang);
            let offset = (r.age * 2.7 - t * 3.8).sin() * t * t * (1. - nap * 0.87);
            p.x += offset * (4. + w * 10.);
            p.z += offset * 8.;
            p.y += r.stretch * t * 14. - r.air * 11. * t;
            (p, 7.7 - 1.5 * t)
        });
        self.mesh.stroke(root, &path, Surface::Coat, 20);
    }
}

fn face_point(x: f32, y: f32) -> Vec3 {
    let u = x / (FACE.x * (1. - 0.12 * y / FACE.y));
    let v = y / FACE.y;
    vec3(x, y, FACE.z * (1. - u * u - v * v).max(0.).sqrt())
}
