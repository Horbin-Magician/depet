//! Project the shared rig and each character's features into the two
//! constant buffers consumed by cat.hlsl. See SOURCE.md for provenance.
#[path = "westie.rs"]
mod westie;
use crate::{
    behavior::{Action, Trick},
    config::Appearance,
    pose::{Pose, cos, sin},
    rig::{DEFAULT_SCALE, Rig},
};
use bytemuck::{Pod, Zeroable};
use glam::{Vec2, Vec3, vec2, vec3};

pub(super) const CAPACITY: usize = 100;
const ORIGIN: Vec2 = vec2(120., 58.);
const CAM_S: f32 = 0.42;
const CAM_C: f32 = 0.9075;
const HEAD_SCALE: f32 = 1.1;

type Float4 = [f32; 4];
#[derive(Default, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Prim {
    pub a: Float4,
    pub b: Float4,
    sh: Float4,
    up: Float4,
    info: Float4,
}

#[cfg(windows)]
impl Prim {
    /// Conservative overlap in the shader's unscaled coordinates. Keep
    /// room for the blended seams, the outline and the soft ground shadow.
    fn overlaps(&self, [l, b, r, t]: [f32; 4], westie: bool) -> bool {
        if westie {
            // Match the trim bounds in westie.hlsl. The underlying head
            // and torso already cast shadows for these surface details.
            let id = self.info[0] as u8;
            let head = id == Part::Head as u8 || id == Part::Beard as u8;
            let jacket = id == Part::Body as u8 || id == Part::Neck as u8;
            if (head && self.info[1] != 0.) || (jacket && self.info[3] != 0.) {
                let [ax, ay, _, ar] = self.a;
                let [bx, by, _, br] = self.b;
                return (ax - ar).min(bx - br) <= r + 13.
                    && (ax + ar).max(bx + br) >= l - 13.
                    && (ay - ar).min(by - br) <= t + 13.
                    && (ay + ar).max(by + br) >= b - 13.;
            }
        }
        let radius = self.a[3].max(self.b[3]);
        let body = radius + 24.;
        let shadow = radius * 0.85 + 32.;
        let overlap = |x: f32, y: f32, x1: f32, y1: f32, dx: f32, dy: f32| {
            x.min(x1) <= r + dx && x.max(x1) >= l - dx && y.min(y1) <= t + dy && y.max(y1) >= b - dy
        };
        let [x, y, x1, y1] = self.sh;
        overlap(self.a[0], self.a[1], self.b[0], self.b[1], body, body)
            || overlap(x, y, x1, y1, shadow, shadow / 2.1)
    }
}

#[derive(Default, Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(super) struct Uniforms {
    pub view: Float4,
    head_c: Float4,
    head_f: Float4,
    head_l: Float4,
    head_u: Float4,
    fur: Float4,
    fur2: Float4,
    eye: Float4,
    pupil: Float4,
    outline: Float4,
    line: Float4,
    inner: Float4,
    accessory: Float4,
    p1: Float4,
    p2: Float4,
    p3: Float4,
}

// The shader indexes these values directly. A change to either layout must
// stay in sync with its C0 and C1 declarations.
const _: () = {
    assert!(size_of::<Prim>() == 5 * 16);
    assert!(size_of::<Uniforms>() == 16 * 16);
};

#[derive(Clone, Copy)]
#[repr(u8)]
enum Part {
    Body,
    Neck,
    Head,
    ForeLeg,
    ForeLow,
    HindLeg,
    HindLow,
    Paw,
    Ear,
    Tail,
    // 10 and 11 are accessory slots in cat.hlsl.
    Muzzle = 12,
    Nose,
    Beard,
    Yarn,
}

#[derive(Clone, Copy, Default)]
pub(super) enum Crop {
    #[default]
    Desktop,
    Thumb,
    Head,
    Studio,
    Card,
}

impl Crop {
    fn origin(self) -> Vec2 {
        match self {
            // The 240 x 220 canvas fits inside DePet's square window. Only
            // the transparent margins change. Its center is still (120,58).
            Self::Desktop => vec2((240. - super::SIDE / DEFAULT_SCALE) / 2., -12.),
            Self::Thumb => vec2(52., 38.),
            Self::Head => vec2(81., 92.),
            Self::Studio => vec2(26., 4.),
            Self::Card => vec2(50., 30.),
        }
    }
    fn scale(self, side: f32) -> f32 {
        match self {
            Self::Desktop => side / (super::SIDE / DEFAULT_SCALE),
            Self::Thumb => side / 142. + 0.0001,
            Self::Head => side / 78. + 0.0001,
            Self::Studio => side / 188.,
            Self::Card => side / 140.,
        }
    }
}

/// Locations in the original 240 by 220 coordinate system. Screen-space
/// effects use the same camera as the bones, including inspection orbits.
#[derive(Clone, Copy)]
pub struct Reaction {
    pub appearance: Appearance,
    pub notice: Option<crate::timer::Notice>,
    pub action: Action,
    pub t: f32,
    pub heading: f32,
    pub head_x: f32,
    pub ear_y: f32,
    pub anchor: [f32; 2],
    pub scale: f32,
    pub origin: [f32; 2],
}

#[derive(Default)]
pub(super) struct Frame {
    pub reaction: Option<Reaction>,
    pub prims: Vec<Prim>,
    pub uniforms: Uniforms,
    crop: Crop,
    peek: f32,
}

fn color(rgb: u32) -> Float4 {
    let channel = |shift: u32| ((rgb >> shift) & 255) as f32 / 255.;
    [channel(16), channel(8), channel(0), 1.]
}

struct Camera {
    heading: (f32, f32),
    roll_x: (f32, f32),
    roll_y: (f32, f32),
    rolling: bool,
    squash: f32,
    lift: f32,
    origin: Vec2,
}

impl Camera {
    fn new(p: &Pose, heading: f32, crop: Crop) -> Self {
        Self {
            heading: (cos(heading), sin(heading)),
            roll_x: (cos(p.roll_x), sin(p.roll_x)),
            roll_y: (cos(p.roll_y), sin(p.roll_y)),
            rolling: p.roll_x.abs() > 0.01 || p.roll_y.abs() > 0.01,
            squash: p.squash,
            lift: p.lift,
            origin: crop.origin(),
        }
    }
    fn rotate(&self, v: Vec3) -> Vec3 {
        if !self.rolling {
            return v;
        }
        let (cy, sy) = self.roll_y;
        let (cx, sx) = self.roll_x;
        let a = vec3(v.x * cy + v.z * sy, v.y, -v.x * sy + v.z * cy);
        vec3(a.x, a.y * cx - a.z * sx, a.y * sx + a.z * cx)
    }
    fn turn(&self, q: Vec3) -> Vec3 {
        let (ch, sh) = self.heading;
        vec3(q.x * ch - q.y * sh, q.x * sh + q.y * ch, q.z)
    }
    fn world(&self, q: Vec3) -> Vec3 {
        let pivot = vec3(0., 0., 23.);
        let mut q = self.rotate(q - pivot) + pivot;
        q.x *= 1. - self.squash * 0.5;
        q.y *= 1. - self.squash * 0.5;
        q.z = q.z * (1. + self.squash) + self.lift;
        self.turn(q)
    }
    fn view(w: Vec3) -> Vec3 {
        vec3(w.x, w.y * CAM_S + w.z * CAM_C, -w.y * CAM_C + w.z * CAM_S)
    }
    fn direction(&self, d: Vec3) -> Vec3 {
        Self::view(self.turn(self.rotate(d)))
    }
    fn project(&self, world: Vec3) -> Vec3 {
        Self::view(world) + ORIGIN.extend(0.) - self.origin.extend(0.)
    }
    fn ground(&self, w: Vec3) -> Vec2 {
        vec2(
            w.x + w.z * 0.24 + ORIGIN.x,
            (w.y - w.z * 0.02) * CAM_S + ORIGIN.y - 1.,
        ) - self.origin
    }
}

struct Builder<'a> {
    camera: Camera,
    prims: &'a mut Vec<Prim>,
}

impl Builder<'_> {
    fn add(
        &mut self,
        a: (Vec3, f32),
        b: (Vec3, f32),
        part: Part,
        blend: f32,
        up: Vec3,
        span: [f32; 3],
    ) {
        let camera = &self.camera;
        let (wa, wb) = (camera.world(a.0), camera.world(b.0));
        let (ga, gb) = (camera.ground(wa), camera.ground(wb));
        self.prims.push(Prim {
            a: camera.project(wa).extend(a.1).to_array(),
            b: camera.project(wb).extend(b.1).to_array(),
            sh: [ga.x, ga.y, gb.x, gb.y],
            up: camera.direction(up).extend(blend).to_array(),
            info: [part as u8 as f32, span[0], span[1], span[2]],
        });
    }
    fn leg(&mut self, root: Vec3, paw: Vec3, front: bool) {
        let knee = root + (paw - root) * 0.52 + vec3(if front { -2. } else { 4. }, 0., 0.);
        let foot = paw + vec3(3.2, 0., 0.);
        let (radius, upper, lower) = if front {
            (8., Part::ForeLeg, Part::ForeLow)
        } else {
            (9.4, Part::HindLeg, Part::HindLow)
        };
        self.add(
            (root, radius),
            (knee, 6.7),
            upper,
            6.,
            Vec3::Z,
            [0., 0.5, 0.],
        );
        self.add((knee, 6.7), (paw, 6.), lower, 4., Vec3::Z, [0.5, 1., 0.]);
        self.add((paw, 6.2), (foot, 6.), Part::Paw, 2., Vec3::Z, [0., 1., 0.]);
    }
    fn tail(&mut self, p: &Pose, time: f32) {
        const N: usize = 18;
        let segment = 60. * (1. - p.tuck * 0.55) / N as f32;
        let mut point = p.hip + p.tail_base;
        let mut elevation = p.tail_up;
        let mut side = p.tail_side;
        let radius = |t: f32| 5.2 - 2.2 * t + if t == 0. { 0.8 } else { 0. };
        for i in 0..N {
            let mut next = point
                + vec3(
                    -cos(elevation) * cos(side),
                    cos(elevation) * sin(side),
                    sin(elevation),
                ) * segment;
            if !self.camera.rolling {
                next.z = next.z.max(4.5);
            }
            let t0 = i as f32 / N as f32;
            let t1 = (i + 1) as f32 / N as f32;
            self.add(
                (point, radius(t0)),
                (next, radius(t1)),
                Part::Tail,
                if i == 0 { 7. } else { 1.5 },
                -Vec3::X,
                [t0, t1, 0.],
            );
            point = next;
            let w = i as f32 / (N - 1) as f32;
            let share = 7. / N as f32 * (0.55 + 0.9 * w);
            elevation += p.tail_curl * 1.16 * share;
            side += (p.tail_side_curl + p.tail_wave * sin(time * 3.2 - w * 3.4)) * share;
        }
    }
}

impl Frame {
    #[cfg(windows)]
    pub(super) fn tile(&self, area: [f32; 4], active: &mut [Prim; CAPACITY]) -> usize {
        let westie = self.uniforms.p3[2] == westie::STYLE;
        let mut count = 0;
        let mut rest = self.prims.as_slice();
        while let Some(first) = rest.first() {
            // westie.hlsl combines each leg's three distances and reads
            // its depth at the paw. Cull the complete leg as a unit.
            let id = first.info[0] as u8;
            let leg = westie && (id == Part::ForeLeg as u8 || id == Part::HindLeg as u8);
            let (group, next) = rest.split_at(if leg { 3 } else { 1 });
            if group.iter().any(|p| p.overlaps(area, westie)) {
                active[count..count + group.len()].copy_from_slice(group);
                count += group.len();
            }
            rest = next;
        }
        count
    }

    // Match the tapered capsules in cat.hlsl. Use the surface closest
    // to the camera, falling back to the nearest segment on the rim.
    pub(super) fn pick(&self, [x, y]: [f32; 2]) -> crate::interaction::Zone {
        use crate::interaction::Zone;
        let point = vec2(x, 1. - y) / self.crop.scale(1.);
        let westie = self.uniforms.p3[2] == westie::STYLE;
        let mut depth = f32::NEG_INFINITY;
        let mut nearest = f32::INFINITY;
        let mut zone = Zone::Head;
        for q in &self.prims {
            let [ax, ay, az, ra] = q.a;
            let [bx, by, bz, rb] = q.b;
            let ear = (westie && q.info[0] == Part::Ear as u8 as f32)
                .then(|| westie::EarSpace::for_prim(q));
            let xy = point - vec2(ax, ay);
            let axis = vec3(bx - ax, by - ay, bz - az);
            let local = ear.map_or(xy, |e| e.flat(xy));
            let axis = ear.map_or(axis, |e| e.project(axis));
            let dir = axis.truncate();
            let len2 = dir.length_squared();
            let dr = rb - ra;
            let tangent = len2 - dr * dr;
            let distance = if tangent <= 0.0001 {
                (local.length() - ra).min((local - dir).length() - rb)
            } else {
                let along = local.dot(dir) + dr * local.perp_dot(dir).abs() / tangent.sqrt();
                let t = (along / len2).clamp(0., 1.);
                (local - dir * t).length() - (ra + dr * t)
            };
            let t = if westie && distance < 0. {
                westie::surface_t(local, axis, ra, dr)
            } else {
                (local.dot(dir) / len2.max(0.001)).clamp(0., 1.)
            };
            let off = local - dir * t;
            let r = ra + dr * t;
            let normal = off.extend((r * r - off.length_squared()).max(0.).sqrt());
            let distance = ear.map_or(distance, |e| {
                distance / e.flat(off.normalize_or_zero()).length().max(1.)
            });
            let depth_offset = axis.z * t + normal.z;
            let z = az + ear.map_or(depth_offset, |e| e.restore(xy, depth_offset));
            if distance < 0. {
                if z <= depth {
                    continue;
                }
                depth = z;
            } else if depth.is_finite() || distance >= nearest {
                continue;
            }
            nearest = distance;
            let up = Vec3::from_slice(&q.up);
            zone = match q.info[0] as u8 {
                i if i == Part::Head as u8 => {
                    let u = &self.uniforms;
                    let h = (point - Vec2::from_slice(&u.head_c)) / u.head_c[3];
                    let v = h.extend((1. - h.length_squared()).max(0.).sqrt());
                    let top = v.dot(Vec3::from_slice(&u.head_u));
                    let front = v.dot(Vec3::from_slice(&u.head_f));
                    let side = v.dot(Vec3::from_slice(&u.head_l)).abs();
                    if front > 0.25 && top < -0.42 {
                        Zone::Chin
                    } else if front > 0.7 && side < 0.28 && (-0.42..0.10).contains(&top) {
                        Zone::Nose
                    } else {
                        Zone::Head
                    }
                }
                i if i == Part::Nose as u8 => Zone::Nose,
                i if i == Part::Yarn as u8 => Zone::Yarn,
                i if i == Part::Beard as u8 => Zone::Chin,
                i if i == Part::Muzzle as u8 => {
                    if normal.dot(up) < -0.25 * r {
                        Zone::Chin
                    } else {
                        Zone::Nose
                    }
                }
                i if i == Part::Ear as u8 => Zone::Ear,
                i if i == Part::Tail as u8 => Zone::Tail,
                i if i == Part::Neck as u8 && normal.dot(up) < 0. => Zone::Chin,
                i if i == Part::Body as u8 && normal.dot(up) < -0.08 * r => Zone::Belly,
                4 | 6 | 7 => Zone::Paw,
                _ => Zone::Back,
            };
        }
        zone
    }

    pub fn build(&mut self, rig: &Rig, orbit: f32, crop: Crop) {
        let westie = rig.appearance == Appearance::Westie;
        let p = &rig.pose;
        self.crop = crop;
        self.prims.clear();
        let mut b = Builder {
            camera: Camera::new(p, rig.yaw() + orbit, crop),
            prims: &mut self.prims,
        };
        if westie && matches!(crop, Crop::Thumb) {
            // Center the shorter silhouette without changing the desktop foot position.
            b.camera.origin -= vec2(4., 9.);
        }
        self.peek = if matches!(crop, Crop::Desktop) {
            rig.peek
        } else {
            0.
        };
        b.camera.origin.x += self.peek * (crate::physics::PET_MARGIN + 9.) / DEFAULT_SCALE;
        let axis = (p.chest - p.hip).normalize();
        let dorsal = vec3(-axis.z, 0., axis.x + 0.001).normalize();
        let whole = [0., 1., 0.];
        b.add(
            (p.hip, p.hip_r),
            (p.chest, p.chest_r),
            Part::Body,
            0.,
            dorsal,
            whole,
        );

        let (cy, sy) = (cos(p.head_yaw), sin(p.head_yaw));
        let (cp, sp) = (cos(p.head_pitch), sin(p.head_pitch));
        let (cr, sr) = (cos(p.head_roll), sin(p.head_roll));
        let forward = vec3(cy * cp, sy * cp, sp);
        let lat = vec3(-sy, cy, 0.);
        let top = forward.cross(lat);
        let left = lat * cr + top * sr;
        let up = top * cr - lat * sr;
        let h = |f: f32, l: f32, u: f32| p.head + (forward * f + left * l + up * u) * HEAD_SCALE;
        let neck = p.chest + (p.head - p.chest) * 0.6;
        b.add(
            (p.chest, p.chest_r * 0.92),
            (neck, 13. * HEAD_SCALE),
            Part::Neck,
            9.,
            dorsal,
            whole,
        );
        let accessory = if westie {
            b.westie_coat(p, dorsal);
            // Share the projected highlight center across both nose volumes.
            let nose = b.westie_head(h, up, forward, p);
            b.westie_legs(p);
            b.westie_tail(p);
            if matches!(crop, Crop::Desktop) {
                b.westie_floor(p, rig.action == Action::Dog(Trick::Dig));
            }
            if let Some(spin) = rig.yarn_spin {
                b.carried_yarn(h(36., 0., -31.), spin, matches!(crop, Crop::Desktop));
            }
            b.camera.project(b.camera.world(nose)).extend(0.).to_array()
        } else {
            b.add(
                (h(-1.5, 0., 2.), 18. * HEAD_SCALE),
                (h(3., 0., -3.), 16. * HEAD_SCALE),
                Part::Head,
                8.,
                up,
                whole,
            );
            let back = p.ear_back;
            for side in [1., -1.] {
                let tall = (24. - 6. * back) * (1. - p.tuck * 0.55);
                let mid = h(-2.5 - 4. * back, side * (11. + 2. * back), 9. + tall * 0.5);
                let tip = h(-4. - 11. * back, side * (13. + 6. * back), 9. + tall);
                b.add(
                    (h(-2., side * 9., 7.), 10.5),
                    (mid, 6.9),
                    Part::Ear,
                    6.,
                    forward,
                    [0., 0.5, side],
                );
                b.add(
                    (mid, 6.9),
                    (tip, 1.5 + p.tuck * 3.),
                    Part::Ear,
                    5.,
                    forward,
                    [0.5, 1., side],
                );
            }
            b.leg(p.chest + vec3(0., 6., -3.), p.fl, true);
            b.leg(p.chest + vec3(0., -6., -3.), p.fr, true);
            b.leg(p.hip + vec3(-1., 7., -3.), p.hl, false);
            b.leg(p.hip + vec3(-1., -7., -3.), p.hr, false);
            b.tail(p, rig.age);
            color(0xd8392f)
        };

        let camera = &b.camera;
        let center = camera.project(camera.world(h(1.2, 0., 0.)));
        self.reaction = if !rig.quiet
            && matches!(crop, Crop::Desktop)
            && (rig.notice.is_some()
                || Reaction::visible(rig.action, rig.elapsed, camera.direction(forward).z > 0.))
        {
            let flat = |pt| camera.project(camera.world(pt)).truncate() + camera.origin;
            let t = ((p.fr.x - p.fl.x) / 12. + 0.5).clamp(0., 1.);
            let anchor = match rig.action {
                Action::Bat | Action::Dog(Trick::Sniff) if westie => {
                    Vec2::from_slice(&accessory) + camera.origin
                }
                Action::Dog(Trick::Shake) => center.truncate() + camera.origin,
                Action::Dog(Trick::Dig) => {
                    let left = Reaction::dig_phase(rig.elapsed) % 2. < 1.;
                    flat(if left { p.fl } else { p.fr }) - vec2(0., 6.)
                }
                _ => flat(p.fl + (p.fr - p.fl) * t + vec3(5., 0., -4.)),
            };
            Some(Reaction {
                appearance: rig.appearance,
                notice: rig.notice,
                action: rig.action,
                t: rig.elapsed,
                heading: rig.yaw() + orbit,
                head_x: center.x + camera.origin.x,
                ear_y: flat(h(-4., 13., 38.)).y.max(flat(h(-4., -13., 38.)).y),
                anchor: anchor.to_array(),
                scale: 1.,
                origin: camera.origin.to_array(),
            })
        } else {
            None
        };
        let fur = color(if westie { 0xfffdf8 } else { 0x050505 });
        self.uniforms = Uniforms {
            view: [0., 0., b.prims.len() as f32, rig.age],
            head_c: center
                .extend(if westie { 22.6 } else { 19. * HEAD_SCALE })
                .to_array(),
            // Spare components carry ear expression and eye focus in the local head frame.
            head_f: camera.direction(forward).extend(p.ear_tilt).to_array(),
            head_l: camera.direction(left).extend(p.focus.x).to_array(),
            head_u: camera.direction(up).extend(p.focus.y).to_array(),
            fur,
            fur2: color(if westie { 0xb4b6c7 } else { 0x2a2a2a }),
            eye: color(if westie { 0x875136 } else { 0xe5b437 }),
            pupil: color(if westie { 0x211c24 } else { 0x050505 }),
            outline: color(if westie { 0x49434d } else { 0xfafaf7 }),
            inner: color(if westie { 0xdb8880 } else { 0x161616 }),
            line: if westie {
                color(0x827786)
            } else {
                fur.map(|v| v + (1. - v) * 0.26)
            },
            accessory,
            p1: [
                0.,
                if westie { westie::BORDER } else { 3.4 },
                rig.eyes as u8 as f32,
                p.eye_open,
            ],
            p2: [p.mouth, if westie { p.tongue } else { -1. }, 0., 1.],
            p3: [
                0.17 * rig.shadow,
                if westie { 0.775 } else { 0.68 },
                if westie { westie::STYLE } else { 0. },
                0.,
            ],
        };
    }

    pub fn reaction(&self, side: u32) -> Option<Reaction> {
        let mut r = self.reaction?;
        r.scale = self.crop.scale(side as f32);
        Some(r)
    }
    pub fn for_target(&self, side: u32) -> Uniforms {
        let mut u = self.uniforms;
        u.view[0] = self.crop.scale(side as f32);
        u.view[1] = side as f32;
        u
    }

    // Restrict the full-screen triangle to the projected volumes and the
    // ground projection. Leave room for the rim, soft unions and sample taps.
    pub fn bounds(&self, scale: f32, side: i32) -> [i32; 4] {
        let mut low = Vec2::splat(f32::INFINITY);
        let mut high = Vec2::splat(f32::NEG_INFINITY);
        for q in &self.prims {
            for (end, ground) in [(q.a, vec2(q.sh[0], q.sh[1])), (q.b, vec2(q.sh[2], q.sh[3]))] {
                let p = vec2(end[0], end[1]);
                let r = Vec2::splat(end[3] + 15.);
                low = low.min(p - r).min(ground - r);
                high = high.max(p + r).max(ground + r);
            }
        }
        let low = (low * scale).floor().as_ivec2();
        let high = (high * scale).ceil().as_ivec2();
        let mut bounds =
            [low.x - 2, side - high.y - 2, high.x + 2, side - low.y + 2].map(|x| x.clamp(0, side));
        // Clip the partial silhouette at the work-area edge even on
        // adjoining monitors. The same crop drives input and shadows.
        let inset = ((super::SIDE * 0.5 - crate::physics::PET_MARGIN) * scale / DEFAULT_SCALE)
            .ceil() as i32;
        if self.peek > 0. {
            bounds[0] = bounds[0].max(inset).min(bounds[2]);
        } else if self.peek < 0. {
            bounds[2] = bounds[2].min(side - inset).max(bounds[0]);
        }
        bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interaction::Zone;

    #[cfg(windows)]
    #[test]
    fn both_lobes_of_an_offered_paw_pad_are_visible_in_either_direction() {
        use crate::model::{Model, Renderer, SurfaceBuffer};
        let mut gpu = Renderer::software().unwrap();
        let mut surface = SurfaceBuffer::default();
        let mut model = Model::default();
        const SIZE: u32 = 564;
        for heading in [-2.48, -std::f32::consts::PI + 2.48] {
            for t in [0.65, 0.96, 1.23] {
                let rig = Rig::still(Action::Dog(Trick::Paw), t, heading);
                model.studio(&rig, 0.);
                let pixels = gpu.draw(&mut surface, &model, SIZE).unwrap();
                let heel = model
                    .cat
                    .prims
                    .iter()
                    .find(|q| q.info[0] == Part::Paw as u8 as f32 && q.up[2] < -0.8)
                    .unwrap();
                let a = Vec3::from_slice(&heel.a);
                let b = Vec3::from_slice(&heel.b);
                let up = Vec3::from_slice(&heel.up);
                let toes = (b - a).normalize();
                // Sample the two round lobes below the wrist, in the paw
                // pad's local frame in westie.hlsl, on its curved surface.
                for x in [-1.54, 1.54] {
                    let xy = (a + b) * 0.5 + x * up.cross(toes) - toes * 3.18;
                    let z = (heel.a[3].powi(2) - (xy - a).length_squared()).sqrt();
                    let hit = (xy - z * up) * Crop::Studio.scale(SIZE as f32);
                    let i = ((SIZE - 1 - hit.y as u32) * SIZE + hit.x as u32) as usize;
                    let [b, g, r, alpha] = pixels.as_chunks::<4>().0[i];
                    assert!(
                        alpha > 250 && r.max(g).max(b) < 160,
                        "{heading} at {t}, lobe {x}: {r},{g},{b}"
                    );
                }
            }
        }
    }

    #[test]
    fn westie_leg_shading_tracks_the_flank_through_a_stride() {
        let mut frame = Frame::default();
        for action in [Action::Walk, Action::Run] {
            for i in 0..32 {
                let rig =
                    Rig::still(action, i as f32 / 60., 0.).with_appearance(Appearance::Westie);
                for view in [0., std::f32::consts::PI] {
                    frame.build(&rig, view, Crop::Studio);
                    let mut feet = 0;
                    for leg in frame.prims.windows(3) {
                        if leg[2].info[0] == Part::Paw as u8 as f32 {
                            let side = if feet % 2 == 0 { -1. } else { 1. };
                            // A raised or tilted paw stays on the same side
                            // as its shoulder, even in the gathered gallop.
                            assert!(leg.iter().all(|q| q.info[1] * side * cos(view) > 0.));
                            feet += 1;
                        }
                    }
                    assert_eq!(feet, 4);
                }
            }
        }
    }

    #[test]
    fn both_westie_ear_tips_are_clickable_throughout_an_orbit() {
        use std::f32::consts::{FRAC_PI_2, TAU};
        let rig = Rig::still(Action::Watch, 0., -FRAC_PI_2).with_appearance(Appearance::Westie);
        let mut frame = Frame::default();
        for i in 0..120 {
            let angle = TAU * i as f32 / 120.;
            frame.build(&rig, angle, Crop::Desktop);
            let scale = frame.crop.scale(1.);
            let ears: Vec<_> = frame
                .prims
                .iter()
                .filter(|e| e.info[0] == Part::Ear as u8 as f32)
                .collect();
            assert_eq!(ears.len(), 2);
            for ear in ears {
                let tip = Vec2::from_slice(&ear.b);
                let root = Vec2::from_slice(&ear.a);
                for offset in [0., 0.12] {
                    let p = tip.lerp(root, offset) * scale;
                    let zone = frame.pick([p.x, 1. - p.y]);
                    assert_eq!(zone, Zone::Ear, "view {angle} offset {offset}");
                }
            }
        }
    }

    #[test]
    fn tail_does_not_make_a_third_ear_in_a_frontal_watch_pose() {
        for step in 0..600 {
            let rig = Rig::still(
                Action::Watch,
                step as f32 / 60.,
                -std::f32::consts::FRAC_PI_2,
            )
            .with_appearance(Appearance::Westie);
            let mut frame = Frame::default();
            frame.build(&rig, 0., Crop::Desktop);
            let tip = frame
                .prims
                .iter()
                .rev()
                .find(|q| q.info[0] == Part::Tail as u8 as f32)
                .unwrap();
            let [x, y, _, r] = tip.b;
            let crown = frame
                .prims
                .iter()
                .filter(|q| q.info[0] == Part::Head as u8 as f32)
                .flat_map(|q| [q.a, q.b])
                .filter_map(|[cx, cy, _, radius]| {
                    let d = radius.powi(2) - (cx - x).powi(2);
                    (d >= 0.).then(|| cy + d.sqrt())
                })
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(
                y + r <= crown,
                "step {step}: tail {} vs crown {crown}",
                y + r
            );
        }
    }

    #[test]
    fn westie_preview_keeps_the_whole_silhouette_in_frame() {
        let rig = Rig::still(Action::Watch, 0., crate::rig::WESTIE_HEADING)
            .with_appearance(Appearance::Westie);
        let mut frame = Frame::default();
        for step in 0..72 {
            frame.build(&rig, step as f32 * std::f32::consts::TAU / 72., Crop::Thumb);
            assert!(frame.prims.len() <= CAPACITY);
            let side = 1. / frame.crop.scale(1.);
            for q in &frame.prims {
                for [x, y, _, radius] in [q.a, q.b] {
                    let margin = radius + frame.uniforms.p1[1];
                    assert!(x.min(y).min(side - x).min(side - y) > margin, "step {step}");
                }
            }
        }
    }

    #[test]
    fn westie_nose_clears_the_dome_and_both_beard_tips_respond_to_touch() {
        let rig = Rig::still(Action::Watch, 0., -std::f32::consts::FRAC_PI_2)
            .with_appearance(Appearance::Westie);
        let mut frame = Frame::default();
        frame.build(&rig, 0., Crop::Desktop);
        let u = &frame.uniforms;
        let center = Vec3::from_slice(&u.head_c);
        let forward = Vec3::from_slice(&u.head_f);
        let nose = Vec3::from_slice(&u.accessory);
        let muzzle = frame
            .prims
            .iter()
            .find(|q| q.info[0] == Part::Muzzle as u8 as f32)
            .unwrap();
        let snout = Vec3::from_slice(&muzzle.a);
        assert!((nose - center).dot(forward) > u.head_c[3]);
        assert!((nose - snout).dot(forward) < muzzle.a[3]);

        // Probe the hanging fur below the head sphere on each side.
        let up = Vec2::from_slice(&u.head_u);
        let scale = frame.crop.scale(1.);
        for side in [-1., 1.] {
            let tip = frame
                .prims
                .iter()
                .filter(|q| q.info[0] == Part::Beard as u8 as f32 && q.info[3] == side)
                .map(|q| Vec2::from_slice(&q.b) - up * (q.b[3] * 0.7))
                .min_by(|a, b| a.y.total_cmp(&b.y))
                .unwrap();
            assert!(tip.distance(center.truncate()) > u.head_c[3]);
            assert_eq!(frame.pick([tip.x * scale, 1. - tip.y * scale]), Zone::Chin);
        }
    }

    #[test]
    fn carried_toy_is_clickable_in_front_and_occluded_behind_the_dog() {
        use crate::behavior::Retrieve;
        use std::f32::consts::{FRAC_PI_2, PI};
        let rig = Rig::still(Action::Fetch(Retrieve::Carry), 0.85, -PI);
        let mut frame = Frame::default();
        for angle in [0., FRAC_PI_2, PI, -FRAC_PI_2] {
            frame.build(&rig, angle, Crop::Desktop);
            let toy = frame
                .prims
                .iter()
                .find(|p| p.info[0] == Part::Yarn as u8 as f32)
                .unwrap();
            let scale = frame.crop.scale(1.);
            let hit = frame.pick([toy.a[0] * scale, 1. - toy.a[1] * scale]);
            assert_eq!(
                hit == Zone::Yarn,
                angle != -FRAC_PI_2,
                "view {angle} hit {hit:?}"
            );
        }
    }

    #[test]
    fn westie_hit_zones_follow_the_visible_bones() {
        let rig = Rig::still(Action::Watch, 0.3, -2.2).with_appearance(Appearance::Westie);
        let mut frame = Frame::default();
        for angle in [0., 0.4, -0.7] {
            frame.build(&rig, angle, Crop::Desktop);
            let scale = frame.crop.scale(1.);
            for (part, zone) in [
                (Part::Nose, Zone::Nose),
                (Part::Beard, Zone::Chin),
                (Part::Ear, Zone::Ear),
                (Part::Tail, Zone::Tail),
            ] {
                // From the front, the body can completely hide the tail.
                if angle > 0. && zone == Zone::Tail {
                    continue;
                }
                assert!(
                    frame
                        .prims
                        .iter()
                        .filter(|q| q.info[0] == part as u8 as f32)
                        .any(|q| {
                            let at = [q.b[0] * scale, 1. - q.b[1] * scale];
                            crate::model::Model::touch_zone(&rig, angle, at) == zone
                        }),
                    "{zone:?} at {angle}"
                );
            }
        }
    }
}
