//! Indexed prop mesh for the interactive yarn ball.
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Surface {
    Yarn = 1,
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
                self.point(
                    joint,
                    surface,
                    unit * radii,
                    (unit / radii).normalize(),
                    unit,
                );
            }
            if i > 0 {
                self.connect(segments);
            }
        }
    }
}
