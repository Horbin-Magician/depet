use crate::screen::Placement;
use depet::interaction::Zone;

#[derive(Clone, Copy)]
pub enum Event {
    Release {
        cursor: [i32; 2],
        placement: Placement,
        velocity: [f32; 2],
    },
    Tap(Zone),
    Jump,
    Recall,
    Restore,
    Stroke(Zone),
    Roll,
    Yarn,
    Preferences,
    Explore,
    Sleep,
    #[cfg(target_os = "macos")]
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Pet,
    Yarn,
}
