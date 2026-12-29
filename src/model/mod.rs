//! DePet's procedural 3D model. Y points up, +Z is the kitten's forward
//! direction before the turn and camera transforms. The unit is a logical pixel.
mod gpu;
mod kitten;
pub use gpu::{Renderer, SurfaceBuffer};
mod mesh;
use crate::rig::Rig;
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, vec3};
use mesh::{Joint, Mesh, Surface};

pub const SIDE: f32 = 180.;
pub const FOOT: f32 = 154.;
const RIM: f32 = 2.35;

#[repr(C)]
#[derive(Default, Clone, Copy, Pod, Zeroable)]
struct Params {
    placement: [f32; 4],
    eyes: [f32; 4],
    head: [f32; 4],
    body: [f32; 4],
}

#[derive(Default)]
pub struct Model {
    mesh: Mesh,
    params: Params,
}

impl Model {
    pub fn triangles(&self) -> usize {
        self.mesh.indices.len() / 3
    }

    /// Extra yaw in radians is independent of the simulated direction. An
    /// orbit can therefore expose the rear during any move, including sleep.
    pub fn kitten(&mut self, rig: &Rig, orbit: f32) {
        self.mesh.clear();
        self.params = Params::default();
        self.build_kitten(rig, orbit);
        self.fit(rig.held);
    }

    fn fit(&mut self, held: f32) {
        // Align the support point after projection, including during a roll.
        let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
        for v in &self.mesh.vertices {
            let p = Vec3::from_array(v.pos);
            low = low.min(p);
            high = high.max(p);
        }
        let size = high - low;
        let floor = SIDE * 0.5 - FOOT + RIM - 10. * held;
        let edge = SIDE * 0.5 - RIM - 1.5;
        let scale = 1.0_f32.min((edge - floor) / size.y).min(2. * edge / size.x);
        let shift = (-edge - low.x * scale).max(0.).min(edge - high.x * scale);
        self.params.placement = [shift, floor - low.y * scale, scale, RIM];
    }

    pub fn yarn(&mut self, spin: f32) {
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 5.],
            ..Default::default()
        };
        let root = Joint::new(
            Vec3::ZERO,
            Quat::from_rotation_z(-spin) * Quat::from_rotation_y(0.4 * spin.sin()),
        );
        self.mesh.oval(root, vec3(82., 82., 82.), Surface::Yarn, 20);
    }

    pub fn heart(&mut self, age: f32) {
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 6.],
            ..Default::default()
        };
        let root = Joint::new(
            vec3(0., 3., 0.),
            Quat::from_rotation_y(0.4 * (age * 3.).sin()),
        );
        for sign in [-1., 1.] {
            let lobes = [
                (vec3(0., -53., 0.), 14.),
                (vec3(sign * 17., -24., 0.), 27.),
                (vec3(sign * 29., -1., 0.), 36.),
                (vec3(sign * 35., 21., 0.), 39.),
            ];
            self.mesh.stroke(root, &lobes, Surface::Heart, 24);
        }
    }

    pub fn dream(&mut self) {
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 5.],
            ..Default::default()
        };
        for (x, y, s) in [(42., 45., 28.), (-38., -29., 20.)] {
            let root = Joint::new(vec3(x, y, 0.), Quat::from_rotation_z(0.06));
            let z = [
                vec3(-s, s, 0.),
                vec3(s, s, 0.),
                vec3(-s, -s, 0.),
                vec3(s, -s, 0.),
            ];
            for segment in z.windows(2) {
                self.mesh.stroke(
                    root,
                    &[(segment[0], 8.), (segment[1], 8.)],
                    Surface::Dream,
                    14,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
