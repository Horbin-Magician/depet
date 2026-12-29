//! Midnight uses projected 3D bones. Toys use a separate indexed mesh pass.
mod gpu;
mod midnight;
pub use gpu::{Renderer, SurfaceBuffer};
mod mesh;
use crate::rig::Rig;
use bytemuck::{Pod, Zeroable};
use glam::{Quat, Vec3, vec3};
use mesh::{Joint, Mesh, Surface};

pub const SIDE: f32 = 180.;
pub const FOOT: f32 = 154.;
use crate::behavior::Action;
use midnight::{Crop, Frame};

#[repr(C)]
#[derive(Default, Clone, Copy, Pod, Zeroable)]
struct Params {
    placement: [f32; 4],
}

#[derive(Default)]
pub struct Model {
    cat: Frame,
    mesh: Mesh,
    params: Params,
}

impl Model {
    pub fn kitten(&mut self, rig: &Rig, orbit: f32) {
        self.cat.build(rig, orbit, Crop::Desktop);
    }

    pub fn studio(&mut self, rig: &Rig, orbit: f32) {
        self.cat.build(rig, orbit, Crop::Studio);
    }

    pub fn thumbnail(&mut self, orbit: f32) {
        let rig = Rig::still(Action::Watch, 0., -2.2);
        self.cat.build(&rig, orbit, Crop::Thumb);
    }

    /// Standing pose used on the original Midnight character card.
    pub fn card(&mut self) {
        let rig = Rig::still(Action::Watch, 0.3, -2.2);
        self.cat.build(&rig, 0., Crop::Card);
    }

    pub fn portrait(&mut self) {
        let mut rig = Rig::still(Action::Sit, 0., -1.75);
        rig.pose.head_pitch = 0.3;
        rig.pose.head_roll = 0.1;
        rig.pose.ear_back = 0.;
        rig.pose.eye_open = 1.;
        rig.shadow = 0.;
        self.cat.build(&rig, 0., Crop::Head);
    }

    pub fn yarn(&mut self, spin: f32) {
        self.cat.prims.clear();
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 5.],
        };
        let root = Joint::new(
            Vec3::ZERO,
            Quat::from_rotation_z(-spin) * Quat::from_rotation_y(0.4 * spin.sin()),
        );
        self.mesh.oval(root, vec3(82., 82., 82.), Surface::Yarn, 20);
    }

    pub fn heart(&mut self, age: f32) {
        self.cat.prims.clear();
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 6.],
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
        self.cat.prims.clear();
        self.mesh.clear();
        self.params = Params {
            placement: [0., 0., 1., 5.],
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
