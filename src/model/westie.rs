//! Westie proportions and features, in the same local axes as the shared rig.
use super::{Builder, Part};
use crate::pose::{Pose, cos, sin};
use glam::{Vec2, Vec3, vec3};

pub(super) const STYLE: f32 = 5.;
pub(super) const BORDER: f32 = 3.85;

// An ear is a flattened taper. Stretch the camera ray's coordinate
// frame so that the ordinary circular cone intersection applies. Share
// the coefficients with picking so a click on the rim hits the ear.
#[derive(Clone, Copy)]
pub(super) struct EarSpace {
    n: Vec2,
    stretch: f32,
    shear: f32,
    depth: f32,
}

impl EarSpace {
    fn new(normal: Vec3) -> Self {
        // Half the thickness in the direction normal to the ear flap.
        let depth = (1. + 3. * normal.z * normal.z).sqrt();
        Self {
            n: normal.truncate(),
            stretch: 3. / (depth * (depth + 2.)),
            shear: 3. * normal.z / (depth * depth),
            depth,
        }
    }

    pub(super) fn for_prim(q: &super::Prim) -> Self {
        Self {
            n: Vec2::from_slice(&q.up),
            stretch: q.info[1],
            shear: q.info[2],
            depth: q.info[3].abs(),
        }
    }

    pub(super) fn flat(self, xy: Vec2) -> Vec2 {
        xy + self.n * (self.stretch * self.n.dot(xy))
    }

    pub(super) fn project(self, axis: Vec3) -> Vec3 {
        let xy = axis.truncate();
        self.flat(xy)
            .extend((axis.z + self.shear * self.n.dot(xy)) * self.depth)
    }

    pub(super) fn restore(self, xy: Vec2, z: f32) -> f32 {
        z / self.depth - self.shear * self.n.dot(xy)
    }
}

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
        for (i, paw) in [p.fl, p.fr, p.hl, p.hr].into_iter().enumerate() {
            let front = i < 2;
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
            // Shade each leg as a unit from the side of the torso it
            // grows out of. Swinging the toes up should not make the
            // far leg flash white as it crosses behind the other one.
            let flank = vec3(if front { 0.58 } else { -0.58 }, side, 0.);
            let facing = self.camera.direction(flank).z + 0.76 * offer;
            let step = p.toe_pitch[i];
            let bend = if front {
                -2.7 - offer * 2.1 - 6.2 * step.abs()
            } else {
                4.6 + 5.1 * step.abs()
            };
            let knee = root.lerp(paw, 0.51) + vec3(bend, side * 0.9, -13.8 * offer);
            // Turn the underside of the offered foot towards the viewer.
            // The pad is painted in this frame, including during an orbit.
            let pitch = 1.86 * offer + step;
            let yaw = -side * 0.87 * offer;
            let along = vec3(cos(yaw), sin(yaw), 0.);
            let up = Vec3::Z * cos(pitch) - along * sin(pitch);
            let foot = paw + (along * cos(pitch) + Vec3::Z * sin(pitch)) * 4.2;
            let shade = [facing, 0., 0.];
            self.add((root, radius), (knee, 6.9), upper, 5., Vec3::Z, shade);
            // The wrist joins inside the heel. A larger end cap there
            // would cover the lower half of the pad when the paw turns.
            let heel = 6.45;
            let wrist = heel - 0.30 - 0.48 * offer;
            self.add((knee, 7.03), (paw, wrist), lower, 3., Vec3::Z, shade);
            let height = self.camera.world(paw).z;
            self.add(
                (paw, heel),
                (foot, 6.55),
                Part::Paw,
                2.,
                up,
                [facing, 0., height],
            );
        }
    }

    pub(super) fn westie_tail(&mut self, p: &Pose) {
        // A carrot, widest at the root. The tip follows the hips by a
        // fraction of a beat, even when the tail points straight up.
        const N: usize = 6;
        let mut point = p.hip + p.tail_base;
        let raised = p.tail_up.clamp(0., 1.);
        let length = (22.7 - 10. * p.tuck) / N as f32;
        let radius = |t: f32| 6.45 - 2.25 * t - 1.85 * t * t;
        for i in 0..N {
            let t = i as f32 / N as f32;
            let end = (i + 1) as f32 / N as f32;
            let elevation = p.tail_up.min(1.48) + (t - 0.4) * 0.31 * raised;
            let delay = 0.96 * t;
            let swing = p.tail_side + p.wag.x * cos(delay) - p.wag.y * sin(delay);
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
        let skirt = (p.hip.z.min(p.chest.z) - 14.).clamp(0., 4.1);
        for sign in [-1., 1.] {
            let flank = side * sign;
            let facing = self.camera.direction(flank).z;
            for (t, sweep, length) in [(0.43, 8.7, 11.8), (0.65, 7.2, 12.9), (0.88, 8.8, 11.5)] {
                let base = p.hip.lerp(p.chest, t) + flank * 8.3;
                let tip = base + flank * 3.4 - spine * sweep - dorsal * (length + skirt);
                self.add(
                    (base, 7.6),
                    (tip, 1.61),
                    Part::Body,
                    2.6,
                    dorsal,
                    [t, facing, sign],
                );
            }
            // Shorter locks turn around the rump, breaking up the outline
            // even when the dog is walking directly away from the camera.
            let haunch = self.camera.direction(flank * 0.77 - spine * 0.64).z;
            for (f, l, length) in [(-11.55, 11.8, 4.35), (-7.4, 15., 9.35)] {
                self.add(
                    (p.hip - spine * 3.7 + flank * 7.1, 8.5),
                    (p.hip + spine * f + flank * l - dorsal * length, 1.73),
                    Part::Body,
                    3.1,
                    dorsal,
                    [-1., haunch, sign],
                );
            }
            let bib = self.camera.direction(flank * 0.69 + spine * 0.72).z;
            self.add(
                (p.chest + flank * 5.4 + spine * 5.4, 9.55),
                (
                    p.chest + spine * 13.25 + flank * 6.1 - dorsal * (9.45 + skirt),
                    1.95,
                ),
                Part::Neck,
                2.3,
                dorsal,
                [0., bib, sign],
            );
            self.add(
                (p.chest + flank * 8.6 + dorsal * 1.8, 7.4),
                (p.chest + flank * 14.6 - spine * 6.1 - dorsal * 9.3, 1.54),
                Part::Neck,
                2.2,
                dorsal,
                [-1., facing, sign],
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
        let jaw = p.mouth.clamp(0., 1.);
        // Skin and hair roots follow the head rigidly. The crown, longer
        // cheek hair and beard have progressively more freedom at the tips.
        let sweep = |f, l, z, loose: f32| {
            let sway = p.ruff * loose;
            h(f, l + sway.x - z * sway.z, z + sway.y + l * sway.z)
        };
        let whole = [0., 1., 0.];
        let mut lock =
            |part, a, b, blend, band, side| self.add(a, b, part, blend, up, [band, 1., side]);
        // A domed skull with a swept crown. Vary the parting a little so
        // the fringe reads as hair even when seen exactly head-on.
        lock(
            Head,
            (h(-3.2, 0., 1.4), 22.2),
            (h(4.3, 0., -1.6), 21.1),
            4.,
            0.,
            0.,
        );
        for (root, tip) in [
            ([-1., -6., 14.], [-2.7, -10.6, 22.8]),
            ([1., -5.5, 15.], [2.4, -4.8, 24.68]),
            ([1., 1., 15.5], [4.3, 4.26, 25.63]),
            ([0., 6., 14.], [3.2, 11.7, 22.6]),
            ([6., 2., 14.], [10.2, -2.85, 23.6]),
        ] {
            lock(
                Head,
                (h(root[0], root[1], root[2]), 8.6),
                (sweep(tip[0], tip[1], tip[2], 0.33), 1.32),
                2.22,
                2.,
                0.,
            );
        }
        for side in [-1., 1.] {
            let tuft = |[f, l, z, r]: [f32; 4]| (h(f, side * l, z), r);
            let end = |[f, l, z, r]: [f32; 4], loose| (sweep(f, side * l, z, loose), r);
            // The short topcoat breaks into longer locks below the ears.
            // Both layers wrap around the occiput instead of ending at the
            // profile. The last two fields select the coat band and hand.
            for (base, tip) in [
                ([-7., 10., 8., 11.7], [-13.6, 19.8, 9.3, 1.45]),
                ([-9., 11., 4., 11.6], [-14.7, 22.4, 1.5, 1.28]),
                ([-8., 12., -1., 11.7], [-13.9, 23.5, -6.9, 1.37]),
                ([-9., 10., -4.7, 11.9], [-15.7, 19.4, -13.8, 1.5]),
                ([-11.8, 6., -5.2, 11.1], [-18.8, 12.6, -16.4, 1.54]),
                ([-13., 3.3, 0., 10.9], [-21.7, 5.4, -12.7, 1.84]),
            ] {
                lock(Head, tuft(base), end(tip, 0.69), 1.55, -1., side);
            }
            // A short, firm brow over the stop, followed by a fan of
            // side whiskers and a soft but square-ended lower jaw.
            lock(
                Head,
                tuft([9., 8., 9.6, 9.4]),
                tuft([17.55, 7.4, 8.15, 5.8]),
                2.,
                3.,
                side,
            );
            for (part, base, tip) in [
                (Head, [1., 10., 10., 12.2], [-0.6, 23.3, 13.3, 1.18]),
                (Head, [3., 12.5, 6.3, 12.1], [0.2, 25.54, 7.4, 1.32]),
                (Head, [4., 14.1, 2., 11.8], [2.6, 27.06, -0.52, 1.21]),
                (Head, [5., 14.4, -3., 11.9], [4.4, 26.96, -8.1, 1.47]),
                (Beard, [6.5, 13.9, -7.5, 11.4], [8.9, 24.15, -14.9, 1.39]),
                (Beard, [9.5, 11.8, -10.8, 10.9], [10.2, 19.4, -20.1, 1.39]),
                (
                    Beard,
                    [13., 8.9, -13.2, 10.7],
                    [13.9, 12.7, -23.35 - 1.1 * jaw, 1.81],
                ),
                (
                    Beard,
                    [16., 4.4, -14.4, 10.1],
                    [18.8, 5.6, -23.9 - 1.3 * jaw, 2.03],
                ),
            ] {
                let loose = if matches!(part, Beard) { 0.96 } else { 0.65 };
                lock(part, tuft(base), end(tip, loose), 1.74, 1., side);
            }
            lock(
                Head,
                tuft([11., 9., -7.7, 10.4]),
                tuft([20.7, 8.8, -10.8, 10.7]),
                2.7,
                0.,
                0.,
            );
            lock(
                Beard,
                tuft([16.7, 8.5, -9., 9.52]),
                end([22.6, 16.2, -16.6 - 0.34 * jaw, 1.39], 0.95),
                1.3,
                4.,
                side,
            );
            lock(
                Beard,
                tuft([18.3, 5.5, -12., 8.8]),
                end([23.3, 11.5, -21.4 - 1.24 * jaw, 1.29], 1.),
                1.6,
                4.,
                side,
            );
            lock(
                Beard,
                tuft([18.4, 3.2, -13., 8.7]),
                end([24.6, 4.4, -18.4 - 1.62 * jaw, 5.46], 0.28),
                2.5,
                0.,
                0.,
            );
        }
        let lateral = up.cross(forward);
        for side in [-1., 1.] {
            // Pricked, wide-set ears with a very short coat. Hinge each
            // one at its base rather than bending the top of the skull.
            let back = (p.ear_back + side * p.ear_tilt).clamp(-0.15, 1.);
            let root = h(-1.6, side * 16.45, 13.1);
            let tip = h(
                -1.25 - 12. * back,
                side * (19.15 + 3.6 * back),
                29.46 - 7.7 * back - 7. * p.tuck,
            );
            let swivel = (0.525 + 0.44 * back - 0.17 * side * p.focus.x).clamp(0.24, 1.13);
            let facing = forward + lateral * (side * swivel);
            let axis = (tip - root).normalize();
            let normal = (facing - axis * axis.dot(facing)).normalize();
            let space = EarSpace::new(self.camera.direction(normal));
            self.add(
                (root, 8.36),
                (tip, 1.67),
                Part::Ear,
                1.85,
                normal,
                [space.stretch, space.shear, side * space.depth],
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
        let left = h(31.7, 2.42, -3.35);
        let right = h(31.7, -2.42, -3.35);
        self.add((right, 3.87), (left, 3.87), Part::Nose, 0.9, up, whole);
        self.add(
            (h(32.4, 0., -4.15), 4.02),
            (h(32.1, 0., -6.12), 2.69),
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
    fn ear_space_matches_a_half_thickness_ellipsoid_at_every_inclination() {
        for i in 0..24 {
            let a = i as f32 * std::f32::consts::TAU / 24.;
            let n = vec3(0.8 * cos(a), 0.6 * cos(a), sin(a));
            let space = EarSpace::new(n);
            for v in [
                n * 0.5,
                vec3(0.6, -0.8, 0.),
                vec3(1., 2., -3.),
                vec3(-2., 5., 8.),
            ] {
                let p = space.project(v);
                assert!((space.restore(v.truncate(), p.z) - v.z).abs() < 0.00001);
                let squared = v.length_squared() + 3. * v.dot(n).powi(2);
                assert!((p.length_squared() - squared).abs() < 0.0001);
            }
        }
    }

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
