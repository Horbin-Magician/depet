//! Westie proportions and features, in the same local axes as the shared rig.
use super::{Builder, Part};
use crate::pose::{Pose, cos, sin};
use glam::{Vec2, Vec3, vec3};

pub(super) const STYLE: f32 = 5.;
pub(super) const BORDER: f32 = 3.85;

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

impl Builder<'_> {
    pub(super) fn carried_yarn(&mut self, center: Vec3, spin: f32, desktop: bool) {
        use crate::{
            model::{FOOT, SIDE, yarn_rotation},
            rig::DEFAULT_SCALE,
        };
        // Same diameter, rolling orientation and outline as the free toy.
        // It shares the head's camera and depth test while in the mouth.
        let r = 17. * (87. / 90.) / DEFAULT_SCALE;
        let [x, y, z, w] = yarn_rotation(spin).to_array();
        self.add((center, r), (center, r), Part::Yarn, w, Vec3::Z, [x, y, z]);
        if desktop {
            let q = self.prims.last_mut().unwrap();
            q.a[1] = q.a[1].max((SIDE - FOOT + 17.) / DEFAULT_SCALE);
            q.b = q.a;
        }
    }

    // A long snout or an outstretched foot can project below the edge of
    // the work area. Reframe the projected dog, including shadows and hit
    // targets. Only the paws dangling over a window should hang below it.
    pub(super) fn westie_floor(&mut self, p: &Pose, digging: bool) {
        use crate::{
            model::{FOOT, SIDE},
            rig::DEFAULT_SCALE,
        };
        let mut lowest = self
            .prims
            .iter()
            .flat_map(|q| [q.a, q.b])
            .map(|end| end[1] - end[3])
            .fold(f32::INFINITY, f32::min);
        if digging {
            // Frame both possible contact points. Switching the paw that
            // bears weight should not pull the planted hind feet upwards.
            for y in [p.fl.y, p.fr.y] {
                let toe = vec3(p.fl.x.max(p.fr.x) + 4.2, y, p.hl.z);
                let at = self.camera.project(self.camera.world(toe));
                lowest = lowest.min(at.y - 6.55);
            }
        }
        let hanging = if self.camera.rolling {
            0.
        } else {
            (5.6 - p.fl.z.min(p.fr.z)).max(0.)
        };
        let shift = (SIDE - FOOT) / DEFAULT_SCALE + BORDER - lowest - hanging;
        if shift > 0. {
            self.camera.origin.y -= shift;
            for q in &mut *self.prims {
                q.a[1] += shift;
                q.b[1] += shift;
                q.sh[1] += shift;
                q.sh[3] += shift;
            }
        }
    }

    pub(super) fn westie_legs(&mut self, p: &Pose) {
        for (paw, front) in [(p.fl, true), (p.fr, true), (p.hl, false), (p.hr, false)] {
            let side = paw.y.signum();
            let offer = if front {
                (-side * p.paw_turn).clamp(0., 1.)
            } else {
                0.
            };
            let (root, radius, upper, lower) = if front {
                (
                    p.chest + vec3(0., 7.3 * side, -2.5),
                    8.25,
                    Part::ForeLeg,
                    Part::ForeLow,
                )
            } else {
                (
                    p.hip + vec3(-1., 7.5 * side, -2.5),
                    9.8,
                    Part::HindLeg,
                    Part::HindLow,
                )
            };
            let bend = if front { -2.7 - offer * 4. } else { 4.6 };
            let knee = root.lerp(paw, 0.51) + vec3(bend, side * 0.9, -9. * offer);
            // Turn the underside of the offered foot towards the viewer.
            // The pad is painted in this frame, including during an orbit.
            let pitch = 1.86 * offer;
            let yaw = -side * 0.87 * offer;
            let along = vec3(cos(yaw), sin(yaw), 0.);
            let up = Vec3::Z * cos(pitch) - along * sin(pitch);
            let foot = paw + (along * cos(pitch) + Vec3::Z * sin(pitch)) * 4.2;
            self.add(
                (root, radius),
                (knee, 6.9),
                upper,
                5.,
                Vec3::Z,
                [0., 0.5, 0.],
            );
            self.add((knee, 6.9), (paw, 6.15), lower, 3., Vec3::Z, [0.5, 1., 0.]);
            let height = self.camera.world(paw).z;
            self.add(
                (paw, 6.45),
                (foot, 6.55),
                Part::Paw,
                2.,
                up,
                [0., 1., height],
            );
        }
    }

    pub(super) fn westie_tail(&mut self, p: &Pose, time: f32) {
        // A carrot, widest at the root. The tip follows the hips by a
        // fraction of a beat, even when the tail points straight up.
        const N: usize = 6;
        let mut point = p.hip + p.tail_base;
        let raised = p.tail_up.clamp(0., 1.);
        let length = (26. - 12. * p.tuck) / N as f32;
        let radius = |t: f32| 6.45 - 2.25 * t - 1.85 * t * t;
        for i in 0..N {
            let t = i as f32 / N as f32;
            let end = (i + 1) as f32 / N as f32;
            let elevation = p.tail_up.min(1.48) + (t - 0.4) * 0.31 * raised;
            let swing = p.tail_side + p.tail_wave * sin(time * 14.2 - 0.96 * t);
            let dir = vec3(-cos(elevation), 0., sin(elevation));
            let axis = vec3(dir.x * cos(swing), sin(swing), dir.z * cos(swing));
            let mut next = point + axis * length;
            if !self.camera.rolling {
                next.z = next.z.max(radius(end));
            }
            self.add(
                (point, radius(t)),
                (next, radius(end)),
                Part::Tail,
                4.6,
                -Vec3::X,
                [t, end, 0.],
            );
            point = next;
        }
    }

    pub(super) fn westie_coat(&mut self, p: &Pose, dorsal: Vec3) {
        // Short jacket over the ribs, long furnishings along the flanks.
        // Anchor both ends to the spine so the fringe folds with a bow.
        let spine = (p.chest - p.hip).normalize();
        let side = dorsal.cross(spine);
        for sign in [-1., 1.] {
            let flank = side * sign;
            let facing = self.camera.direction(flank).z;
            for (t, sweep, depth) in [(0.48, 10.8, 11.), (0.79, 10.2, 12.1)] {
                let base = p.hip.lerp(p.chest, t) + flank * 7.2;
                let tip = base + flank * 2. - spine * sweep - dorsal * depth;
                self.add(
                    (base, 8.4),
                    (tip, 2.1),
                    Part::Body,
                    3.,
                    dorsal,
                    [t, facing, sign],
                );
            }
            let base = p.chest + flank * 5. + spine * 5.;
            let tip = base + spine * 5. - dorsal * 11.;
            self.add(
                (base, 9.6),
                (tip, 2.15),
                Part::Neck,
                2.8,
                dorsal,
                [0., facing, sign],
            );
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
        let mut lock = |part, a, b, blend, curl| self.add(a, b, part, blend, up, [0., 1., curl]);
        // Round skull and three uneven, windswept little locks between
        // the ears. These are volumes so they read in silhouette too.
        lock(
            Head,
            (h(-2., 0., 1.), 21.3),
            (h(4., 0., -1.6), 20.8),
            5.,
            0.,
        );
        lock(
            Head,
            (h(2., -5., 14.), 8.2),
            (h(4., -7., 21.3), 1.45),
            1.8,
            0.,
        );
        lock(
            Head,
            (h(4., -3.8, 15.), 7.8),
            (h(4.3, 1.8, 23.6), 1.5),
            1.5,
            0.,
        );
        lock(
            Head,
            (h(3., 3., 14.55), 7.7),
            (h(4.8, 7.8, 22.), 1.55),
            1.6,
            0.,
        );
        for side in [-1., 1.] {
            let tuft = |f, l: f32, z, r| (h(f, side * l, z), r);
            // Fan the coat out around the eyes, then down into a rounded
            // beard. Broad roots keep the skull continuous behind the ears.
            lock(
                Head,
                tuft(-3., 10.7, 4.5, 12.),
                tuft(-9., 21., 1.8, 2.2),
                2.1,
                0.,
            );
            lock(
                Head,
                tuft(-4., 12., -1.8, 11.4),
                tuft(-11., 19.4, -10., 2.),
                1.55,
                0.,
            );
            lock(
                Head,
                tuft(3., 12.1, 8.3, 12.6),
                tuft(1., 23.65, 8.1, 1.2),
                1.1,
                side,
            );
            lock(
                Head,
                tuft(5., 14.2, 2.5, 11.45),
                tuft(4., 26.2, 0.45, 1.2),
                1.4,
                side,
            );
            lock(
                Head,
                tuft(5., 14.9, -3.85, 11.55),
                tuft(5., 26., -7.3, 1.7),
                1.25,
                side,
            );
            lock(
                Beard,
                tuft(6., 14., -8., 11.),
                tuft(7.5, 22.3, -14.95, 2.8),
                1.45,
                side,
            );
            lock(
                Beard,
                tuft(9., 11.5, -10.1, 10.85),
                tuft(12.7, 17.95, -19.6, 2.45),
                1.55,
                0.,
            );
            lock(
                Beard,
                tuft(12., 8.4, -12., 10.65),
                tuft(16.3, 10.4, -19.05, 6.55),
                1.5,
                side,
            );
            lock(
                Beard,
                tuft(15., 4.3, -14.6, 9.9),
                tuft(18., 4.2, -21.65, 5.),
                1.65,
                0.,
            );
            // Projecting, broad whisker pads with a short fringe below.
            lock(
                Head,
                tuft(11., 9., -7.7, 10.4),
                tuft(19.3, 8., -9.9, 9.65),
                2.65,
                0.,
            );
            lock(
                Beard,
                tuft(18., 8.2, -10., 8.4),
                tuft(22., 13.6, -16.8, 1.65),
                1.1,
                0.,
            );
        }
        for side in [-1., 1.] {
            let back = (p.ear_back + side * p.ear_tilt).clamp(-0.15, 1.);
            let tip = h(
                -3.2 - 10. * back,
                side * (17.4 + 4.5 * back),
                28.4 - 8. * back - 10. * p.tuck,
            );
            let root = h(-1., side * 11.8, 11.);
            self.add(
                (root, 10.25),
                (tip, 2.45),
                Part::Ear,
                2.65,
                forward,
                [0., 1., side],
            );
        }
        // The leather of the nose bulges out in front of the bridge, with
        // a wide top and a narrower lower lobe leading to the lip.
        let muzzle = h(19.7, 0., -8.35);
        self.add(
            (muzzle, 13.35),
            (muzzle, 13.35),
            Part::Muzzle,
            3.3,
            up,
            whole,
        );
        let left = h(31.7, 2.04, -3.25);
        let right = h(31.7, -2.04, -3.25);
        self.add((right, 3.67), (left, 3.67), Part::Nose, 0.9, up, whole);
        self.add(
            (h(32.2, 0., -3.9), 3.82),
            (h(32.1, 0., -6.05), 2.56),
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
}
