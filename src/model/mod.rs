//! Midnight uses projected 3D bones. Toys use a separate indexed mesh pass.
mod gpu;
mod midnight;
pub use gpu::{Renderer, SurfaceBuffer};
pub use midnight::Reaction;
mod mesh;
use crate::rig::Rig;
use glam::Quat;

pub const SIDE: f32 = 180.;
// At the default desktop projection Midnight's standing paw outline ends
// at y=138.5. The remaining space lets a draped paw hang over a window.
pub const FOOT: f32 = 139.;
use crate::behavior::Action;
use midnight::{Crop, Frame};

#[derive(Default)]
pub struct Model {
    cat: Frame,
    spin: Quat,
}

impl Model {
    /// Classify a click in top-left-relative client fractions. The HWND
    /// silhouette has already excluded shadows, holes and decorations.
    pub fn touch_zone(rig: &Rig, orbit: f32, relative: [f32; 2]) -> crate::interaction::Zone {
        let mut frame = Frame::default();
        frame.build(rig, orbit, Crop::Desktop);
        frame.pick(relative)
    }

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

    pub fn reaction(&self, side: u32) -> Option<Reaction> {
        self.cat.reaction(side)
    }

    pub fn yarn(&mut self, spin: f32) {
        self.cat.prims.clear();
        self.cat.reaction = None;
        self.spin = Quat::from_rotation_z(-spin) * Quat::from_rotation_y(0.4 * spin.sin());
    }
}
