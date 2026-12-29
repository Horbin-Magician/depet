//! Object-space primitives for the kitten. Meshes share a camera frame and a
//! depth buffer. No camera-facing cutouts are used for the eyes, ears or tail.
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Surface {
    Coat = 1,
    Head,
    Chest,
    Ear,
    Eye,
    Nose,
    Mouth,
    Tongue,
    Lid,
    Paw,
    Pad,
    Yarn,
    Heart,
    Dream,
    Smile,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub(super) struct Vertex {
    pub pos: [f32; 3],
    pub(super) material: f32,
    pub normal: [f32; 3],
    shade: f32,
    local: [f32; 3],
    extra: f32,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Joint {
    pub center: Vec3,
    pub axes: Quat,
}

impl Joint {
    pub fn new(center: Vec3, axes: Quat) -> Self {
        Self { center, axes }
    }
    pub fn at(self, offset: Vec3) -> Self {
        Self::new(self.point(offset), self.axes)
    }
    pub fn rotate(self, rotation: Quat) -> Self {
        Self::new(self.center, self.axes * rotation)
    }
    pub fn point(self, local: Vec3) -> Vec3 {
        self.center + self.axes * local
    }
}

#[derive(Default)]
pub(super) struct Mesh {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
}

impl Mesh {
    pub fn clear(&mut self) {
        self.vertices.clear();
        self.indices.clear();
    }

    fn point(&mut self, joint: Joint, surface: Surface, pos: Vec3, normal: Vec3, local: Vec3) {
        self.vertices.push(Vertex {
            pos: joint.point(pos).to_array(),
            material: surface as u32 as f32,
            normal: (joint.axes * normal).to_array(),
            shade: 1.,
            local: local.to_array(),
            extra: 0.,
        });
    }

    fn connect(&mut self, segments: usize) {
        let n = segments as u32;
        let base = self.vertices.len() as u32 - n * 2;
        for i in 0..n {
            let a = base + i;
            let b = base + (i + 1) % n;
            self.indices
                .extend_from_slice(&[a, b, a + n, b, b + n, a + n]);
        }
    }

    pub fn oval(&mut self, joint: Joint, radii: Vec3, surface: Surface, steps: usize) {
        let segments = steps * 2;
        for i in 0..=steps {
            let (y, ring) = (PI * i as f32 / steps as f32 - FRAC_PI_2).sin_cos();
            for j in 0..segments {
                let (s, c) = (TAU * j as f32 / segments as f32).sin_cos();
                let unit = vec3(s * ring, y, c * ring);
                let mut point = unit * radii;
                let mut normal = unit / radii;
                // The cheeks are wider below the eyes. Apply the inverse
                // transpose of this displacement to keep highlights continuous.
                let spread = match surface {
                    Surface::Head => 0.12,
                    Surface::Chest => 0.16,
                    Surface::Nose => -0.42,
                    _ => 0.,
                };
                let factor = 1. - y * spread;
                point.x *= factor;
                normal.x /= factor;
                normal.y += normal.x * spread * radii.x * unit.x / radii.y;
                self.point(joint, surface, point, normal.normalize(), unit);
            }
            if i > 0 {
                self.connect(segments);
            }
        }
    }

    /// A shallow cornea, fitted to the cheek. The lip of each lens is embedded
    /// in the head, so the far eye disappears naturally at profile angles.
    pub fn eye(&mut self, joint: Joint, x: f32, open: f32) {
        let sample = |u: f32, v: f32| {
            let p = super::kitten::face_point(x + 8.65 * u, 0.65 + 9.4 * v * open);
            p + Vec3::Z * (0.18 + open * 1.16 * (1. - u * u - v * v))
        };
        for ring in 0..=9 {
            let r = ring as f32 / 9.;
            for j in 0..40 {
                let (s, c) = (TAU * j as f32 / 40.).sin_cos();
                let (u, v) = (c * r, s * r);
                let p = sample(u, v);
                let normal = (sample(u + 0.01, v) - p)
                    .cross(sample(u, v + 0.01) - p)
                    .normalize();
                self.point(joint, Surface::Eye, p, normal, vec3(u, v, 1. - r * r));
            }
            if ring > 0 {
                self.connect(40);
            }
        }
    }

    /// Round-tipped, curved ear with thickness. Its inner colour is evaluated
    /// on the front side of the ear surface, so it never shows through the back.
    pub fn ear(&mut self, joint: Joint, side: f32) {
        let segments = 32;
        let profile = |t: f32| {
            let w = (1. - t).max(0.).powf(0.68);
            (
                vec3(
                    side * (13.8 * t - 1.4 * (PI * t).sin()),
                    43. * t,
                    -3.5 * t + 3. * t * t,
                ),
                vec3(18.4 * w, 0., 13.4 * w),
            )
        };
        for i in 0..=20 {
            let t = 1. - (1. - i as f32 / 20.).powi(2);
            let (p, r) = profile(t);
            for j in 0..segments {
                let (s, c) = (TAU * j as f32 / segments as f32).sin_cos();
                let ring = vec3(s, 0., c);
                let (p1, r1) = profile(t + 0.0005);
                let (p0, r0) = profile(t - 0.0005);
                let tangent = p1 - p0 + (r1 - r0) * ring;
                let normal = if i == 20 {
                    Vec3::Y
                } else {
                    vec3(c * r.x, 0., -s * r.z).cross(tangent).normalize()
                };
                self.point(joint, Surface::Ear, p + ring * r, normal, vec3(s, t, c));
            }
            if i > 0 {
                self.connect(segments);
            }
        }
    }

    /// Sweep a variable-radius tube along joints. Parallel transport keeps
    /// successive rings aligned through a tight curl or a turn towards camera.
    pub fn stroke(&mut self, joint: Joint, path: &[(Vec3, f32)], surface: Surface, sides: usize) {
        let mut across = Vec3::ZERO;
        let last = path.len() - 1;
        for (i, &(point, radius)) in path.iter().enumerate() {
            let prev = path[i.saturating_sub(1)];
            let next = path[(i + 1).min(last)];
            let axis = (next.0 - prev.0).normalize_or(Vec3::Y);
            across = (across - axis * across.dot(axis)).normalize_or(axis.any_orthonormal_vector());
            let other = axis.cross(across);
            let slope = (prev.1 - next.1) / (next.0 - prev.0).length().max(0.1);
            let first_ring = if i == 0 { -4 } else { 0 };
            let last_ring = if i == last { 4 } else { 0 };
            for cap in first_ring..=last_ring {
                let (a, b) = (cap as f32 * FRAC_PI_2 / 4.).sin_cos();
                for j in 0..sides {
                    let (s, c) = (TAU * j as f32 / sides as f32).sin_cos();
                    let out = across * c + other * s;
                    let unit = axis * a + out * b;
                    let normal = if cap == 0 {
                        (out + axis * slope).normalize()
                    } else {
                        unit
                    };
                    self.point(joint, surface, point + unit * radius, normal, unit);
                }
                if i > 0 || cap > first_ring {
                    self.connect(sides);
                }
            }
        }
    }
}

pub(super) fn cubic([a, b, c, d]: [Vec3; 4], t: f32) -> Vec3 {
    let s = 1. - t;
    a * (s * s * s) + b * (3. * s * s * t) + c * (3. * s * t * t) + d * (t * t * t)
}
