//! Westie proportions and features, in the same local axes as the shared rig.
use super::{Builder, Part};
use crate::pose::{Pose, cos, sin, smooth, wrap};
use glam::{Vec2, Vec3, vec3};
use std::f32::consts::FRAC_PI_2;

pub(super) const STYLE: f32 = 5.;

// Match coatSurface in westie.hlsl when picking through overlapping
// volumes. Maximize depth over the spheres of a linearly tapered bone.
pub(super) fn surface_t(v: Vec2, axis: Vec3, radius: f32, dr: f32) -> f32 {
    let dz = axis.z;
    let c = axis.truncate().length_squared() - dr * dr;
    let w = c + dz * dz;
    if w <= 1e-4 || (c <= 0. && dr * dz >= 0.) {
        return if dr > 0. || (dr == 0. && dz > 0.) {
            1.
        } else {
            0.
        };
    }
    let h = radius * radius - v.length_squared();
    let b = v.dot(axis.truncate()) + radius * dr;
    let root = dz * ((b * b + c * h) / w).max(0.).sqrt();
    if b * root < 0. {
        ((b * b - dz * dz * h) / (w * (b - root))).clamp(0., 1.)
    } else if c > 0. {
        ((b + root) / c).clamp(0., 1.)
    } else if dr > 0. {
        1.
    } else {
        0.
    }
}

pub(super) fn pose(mut p: Pose, heading: f32, time: f32) -> Pose {
    // Compress the standing legs without lowering a crouched or sleeping dog.
    let standing = smooth((p.chest.z - 16.) / 17.);
    p.hip.z -= 1.9 * smooth((p.hip.z - 17.) / 15.);
    p.chest.z -= 1.9 * standing;
    p.hip_r += 0.4;
    p.chest_r += 1.1;
    // Leave clearance for the longer beard over the paws and the floor.
    p.head.z += 2.45 * standing;
    p.head.x += 1.8 * standing;
    p.head.z = p.head.z.max(27.5);
    let turn = wrap(-FRAC_PI_2 - heading).clamp(-1.1, 1.1);
    p.head_yaw += turn * 0.48 * p.attention;
    p.head_roll -= turn * 0.048 * p.attention;
    p.head_pitch += 0.055 * p.attention - 0.10 * (1. - p.attention) * standing;
    // Separate the rear paws slightly in the three-quarter stance.
    let stance = cos(heading) * p.attention;
    p.hr.x -= 3.1 * stance;
    p.hl.x += 3.1 * stance;
    let lift = stance.abs() * smooth((cos(time * 1.45) + 0.1) / 0.9);
    let paw = if stance < 0. { &mut p.fr } else { &mut p.fl };
    *paw += vec3(17.5, 0., 13.6) * lift;
    p.mouth = p.mouth.max(p.pant * (0.85 + 0.065 * sin(6. * time)));
    p
}

impl Builder<'_> {
    pub(super) fn westie_tail(&mut self, p: &Pose, time: f32) {
        let base = p.hip + p.tail_base;
        let raised = p.tail_up.clamp(0., 1.);
        let angle = (p.tail_up + 0.20 * raised).min(1.4);
        let wag = (p.tail_side * 0.45 + 0.22 * sin(time * 5.)) * raised;
        let axis = |a: f32| {
            let y = cos(a) * sin(p.tail_side);
            vec3(
                -cos(a) * cos(p.tail_side),
                y * cos(wag) + sin(a) * sin(wag),
                sin(a) * cos(wag) - y * sin(wag),
            )
        };
        // Short, plumed carrot tail. The tip trails the base in a soft arc.
        const N: usize = 7;
        let length = (23.5 - 10. * p.tuck) / N as f32;
        let mut point = base;
        for i in 0..N {
            let t = i as f32 / N as f32;
            let next_t = (i + 1) as f32 / N as f32;
            let radius = |v: f32| 6.3 - 3.0 * v;
            let bend = (t - 0.36) * 0.72 * raised;
            let mut next = point + axis(angle + bend) * length;
            if !self.camera.rolling {
                next.z = next.z.max(radius(next_t));
            }
            self.add(
                (point, radius(t)),
                (next, radius(next_t)),
                Part::Tail,
                5.8,
                -Vec3::X,
                [t, next_t, 0.],
            );
            point = next;
        }
    }

    pub(super) fn westie_head(
        &mut self,
        h: impl Fn(f32, f32, f32) -> Vec3,
        up: Vec3,
        forward: Vec3,
        p: &Pose,
    ) -> Vec3 {
        use Part::{Beard, Head};
        let whole = [0., 1., 0.];
        // A nonzero info.w gives the direction of a curved hair accent.
        let mut lock = |part, a, b, blend, curl| self.add(a, b, part, blend, up, [0., 1., curl]);
        // Dome and swept forelock.
        lock(Head, (h(-2., 0., 1.), 20.), (h(3., 0., -2.), 20.2), 6., 0.);
        lock(
            Head,
            (h(5., -1., 14.), 8.4),
            (h(5., 1.5, 19.8), 5.15),
            2.3,
            0.,
        );
        lock(
            Head,
            (h(5., 1., 19.5), 5.38),
            (h(5., 5.6, 25.2), 1.6),
            2.4,
            0.,
        );
        for side in [-1., 1.] {
            let tuft = |f, l: f32, z, r| (h(f, side * l, z), r);
            // The two upper locks sweep out, then round back into the cheek.
            lock(
                Head,
                tuft(3., 12.6, 8.5, 12.35),
                tuft(6., 24.2, 6.5, 1.45),
                1.43,
                side,
            );
            lock(
                Head,
                tuft(5., 13.2, -0.4, 12.65),
                tuft(7., 25.65, -4.2, 1.63),
                1.4,
                side,
            );
            lock(
                Head,
                tuft(6., 15.6, -6.1, 10.4),
                tuft(8., 21.1, -11.2, 5.2),
                1.35,
                0.,
            );
            // Three fuller locks on each side form the split beard.
            lock(
                Beard,
                tuft(7., 13., -8., 9.7),
                tuft(11., 17.2, -14.9, 6.55),
                1.2,
                side,
            );
            lock(
                Beard,
                tuft(9., 9., -11., 9.5),
                tuft(14.5, 12.4, -16.65, 7.6),
                1.15,
                0.,
            );
            lock(
                Beard,
                tuft(13., 6., -12.2, 8.6),
                tuft(19.5, 6.8, -18.45, 8.95),
                1.05,
                side,
            );
            // Whisker pads flank the exposed, animated lip surface.
            lock(
                Head,
                tuft(10., 9., -8., 10.5),
                tuft(20.65, 7.65, -9.65, 9.15),
                2.95,
                0.,
            );
        }
        for side in [-1., 1.] {
            let back = p.ear_back;
            let tip = h(
                -3. - 10. * back,
                side * (15.85 + 4. * back),
                25.35 - 8. * back - 10. * p.tuck,
            );
            let root = h(-1., side * 10.5, 10.);
            self.add(
                (root, 10.6),
                (tip, 3.7),
                Part::Ear,
                3.5,
                forward,
                [0., 1., side],
            );
        }
        // The snout projects beyond the beard, with the nose set just
        // above the lip so it stays in profile as the head turns.
        let muzzle = h(20.25, 0., -8.45);
        self.add((muzzle, 13.1), (muzzle, 13.1), Part::Muzzle, 3.3, up, whole);
        let left = h(31.55, 1.6, -4.0);
        let right = h(31.55, -1.6, -4.0);
        self.add((right, 2.94), (left, 2.94), Part::Nose, 1.3, up, whole);
        self.add(
            (h(31.6, 0., -4.4), 3.28),
            (h(31.7, 0., -6.05), 2.03),
            Part::Nose,
            0.6,
            up,
            whole,
        );
        (left + right) * 0.5
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        behavior::Action,
        rig::{Rig, WESTIE_HEADING},
    };

    #[test]
    fn surface_depth_matches_a_sweep_of_spheres() {
        // Oblique, end-on and nested projections, including both directions
        // of a taper whose projected length almost equals its radius change.
        for (axis, dr) in [
            (vec3(6., 3., -4.), -1.),
            (vec3(0., 0., 7.), 0.),
            (vec3(0., 0., 7.), -2.),
            (vec3(2., 0., 3.), -2.),
            (vec3(1.9999, 0., -3.), 2.),
            (vec3(2.0001, 0., 3.), -2.),
            (vec3(0., 0., 1.), -2.),
        ] {
            for x in -5..=9 {
                for y in -4..=4 {
                    let v = Vec2::new(x as f32 + 0.1, y as f32);
                    let depth = |t: f32| {
                        let off = v - axis.truncate() * t;
                        let h = (4. + dr * t).powi(2) - off.length_squared();
                        (h >= 0.).then(|| axis.z * t + h.sqrt())
                    };
                    let sampled = (0..=256)
                        .filter_map(|i| depth(i as f32 / 256.))
                        .reduce(f32::max);
                    if let Some(z) = sampled {
                        let t = surface_t(v, axis, 4., dr);
                        assert!((0.0..=1.0).contains(&t));
                        assert!(
                            depth(t).is_some_and(|hit| hit + 1e-4 >= z),
                            "{v:?} on {axis:?}, dr {dr}, t {t}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn watch_lifts_one_paw_and_walking_keeps_the_original_stride() {
        let watch = Rig::still(Action::Watch, 0., WESTIE_HEADING);
        let greeting = pose(watch.pose, watch.heading, 0.);
        assert!(greeting.fr.z > greeting.fl.z + 8.);
        assert_eq!(greeting.fl, watch.pose.fl);
        let relaxed = pose(watch.pose, watch.heading, 2.);
        assert_eq!(relaxed.fr, watch.pose.fr);
        for action in [Action::Walk, Action::Run, Action::Sleep] {
            let r = Rig::still(action, 1.2, WESTIE_HEADING);
            let p = pose(r.pose, r.heading, r.age);
            assert_eq!(
                [p.fr, p.fl, p.hr, p.hl],
                [r.pose.fr, r.pose.fl, r.pose.hr, r.pose.hl]
            );
        }
    }
}
