//! Match desktop intents to the selected pet's animator. Motion is kept
//! separate from the inspection camera so an orbit never twists the neck.
use crate::{
    behavior::{Action, Pet, RUN_SPEED, Retrieve, Trick, WALK_SPEED},
    config::Appearance,
    pose::{DogGait, Eyes, Motion, Pose, cos, smooth, wrap},
};
use rand::Rng;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub const DEFAULT_HEADING: f32 = -2.3;
pub(crate) const WESTIE_HEADING: f32 = -2.48;
/// Cat Cursor's initial 72% character size, independent of Windows DPI.
pub const DEFAULT_SCALE: f32 = 0.72;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rig {
    pub appearance: Appearance,
    pub(crate) pose: Pose,
    pub(crate) heading: f32,
    pub(crate) eyes: Eyes,
    pub(crate) age: f32,
    pub(crate) shadow: f32,
    velocity: Pose,
    pub(crate) action: Action,
    pub(crate) elapsed: f32,
    pub(crate) quiet: bool,
    pub(crate) yarn_spin: Option<f32>,
    pub(crate) peek: f32,
    pub notice: Option<crate::timer::Notice>,
    phase: f32,
    last_x: Option<f32>,
    resting: f32,
    speed: f32,
    turn: f32,
    blink: f32,
    twitch: f32,
    spin: f32,
}

impl Default for Rig {
    fn default() -> Self {
        Self::still(Action::Watch, 0., DEFAULT_HEADING)
    }
}

impl Rig {
    /// Sample a single pose in the same way as Still.Image / Animator.seek.
    pub fn still(action: Action, t: f32, heading: f32) -> Self {
        let appearance = if matches!(action, Action::Dog(_) | Action::Fetch(_)) {
            Appearance::Westie
        } else {
            Appearance::default()
        };
        Self::sample(action, t, heading, appearance)
    }

    fn sample(action: Action, t: f32, heading: f32, appearance: Appearance) -> Self {
        let phase = match (appearance, DogGait::travel(action, t)) {
            (Appearance::Westie, Some(gait)) => {
                let speed = match action {
                    Action::Walk => WALK_SPEED,
                    Action::Run => RUN_SPEED,
                    _ => Retrieve::SPEED,
                };
                gait.elapsed * speed / (DEFAULT_SCALE * gait.length)
            }
            _ => {
                t * match action {
                    Action::Walk => 1.6,
                    Action::Run => 2.6,
                    _ => 1.3,
                }
            }
        };
        let motion = Motion {
            action,
            elapsed: t,
            time: t,
            phase,
            heading,
            push: 0.,
            turn: 0.,
            blink: false,
            twitch: 0.,
            gaze: [0.; 2],
            zone: Default::default(),
            sway: 0.,
        };
        Self {
            appearance,
            pose: motion.target(appearance),
            heading,
            eyes: motion.eyes(appearance),
            age: t,
            shadow: 1.,
            velocity: Pose::default(),
            action,
            elapsed: t,
            quiet: false,
            yarn_spin: matches!(action, Action::Fetch(Retrieve::Carry | Retrieve::Give))
                .then_some(0.),
            peek: if action == Action::Peek {
                cos(heading).signum() * smooth(t / 0.86) * (1. - smooth((t - 2.36) / 0.94))
            } else {
                0.
            },
            notice: None,
            phase: motion.phase,
            last_x: None,
            resting: 0.,
            speed: 0.,
            turn: 0.,
            blink: 2.,
            twitch: 3.,
            spin: Self::spin(action, t),
        }
    }
    pub fn with_appearance(self, appearance: Appearance) -> Self {
        if self.appearance == appearance {
            self
        } else {
            Self::sample(self.action, self.elapsed, self.heading, appearance)
        }
    }
    pub(crate) fn yaw(&self) -> f32 {
        self.heading + self.spin
    }
    fn spin(action: Action, t: f32) -> f32 {
        match action {
            Action::Purr => smooth(t / 2.) * TAU,
            Action::Chase => smooth(t / 2.75) * TAU * 2.,
            _ => 0.,
        }
    }

    fn transition(&mut self, next: Action) {
        use Action::*;
        if next == self.action {
            return;
        }
        self.velocity.squash += match (self.action, next) {
            (Run, Watch | Walk) | (Roll, _) => -2.6,
            (_, Run) => -1.6,
            (_, Sit | Sleep) => -1.4,
            (_, Meow | Purr) => 1.8,
            (_, Stretch | Wake) => 1.,
            _ => 0.,
        };
        self.action = next;
    }

    pub fn silence_effects(&mut self) {
        self.quiet = true;
    }
    pub fn update(&mut self, pet: &Pet, dt: f32) {
        self.quiet = false;
        use Action::*;
        let changed = self.appearance != pet.appearance();
        self.appearance = pet.appearance();
        self.yarn_spin = pet.carrying().then_some(pet.spin);
        if dt <= 0. && !changed {
            return;
        }
        let dt = dt.max(1e-5);
        self.age = pet.age;
        // Stand first, then sit once the area has been quiet for six seconds.
        self.resting = if matches!(pet.action, Sit | Watch) {
            self.resting + dt
        } else {
            0.
        };
        let action = match pet.action {
            _ if pet.at_exit() => Air,
            Sit if self.resting < 6. => Watch,
            other => other,
        };
        let previous = self.action;
        self.transition(action);
        let t = pet.elapsed;
        self.elapsed = t;
        self.spin = Self::spin(action, t);
        self.peek = if action == Peek {
            pet.direction * smooth(t / 0.86) * (1. - smooth((t - 2.36) / 0.94))
        } else {
            0.
        };
        let target =
            match action {
                Peek if pet.direction > 0. => -0.65,
                Peek => -PI + 0.65,
                Drape => -1.38,
                Walk | Run | Bat | Stalk | Reach | Nuzzle | Pounce | Fetch(_) => {
                    if pet.direction < 0. { -PI } else { 0. }
                }
                Purr | Held | Roll | Chase => self.heading,
                _ if self.resting < 0.35 && matches!(action, Watch | Sit) => self.heading,
                Dog(Trick::Dig | Trick::Sniff | Trick::Bow) => {
                    let yaw = if action == Dog(Trick::Dig) {
                        2.92
                    } else {
                        2.68
                    };
                    if cos(self.heading) <= 0. {
                        -yaw
                    } else {
                        -PI + yaw
                    }
                }
                Watch | Dog(_) | Tilt if self.appearance == Appearance::Westie => {
                    if cos(self.heading) <= 0. {
                        WESTIE_HEADING
                    } else {
                        -PI - WESTIE_HEADING
                    }
                }
                _ if cos(self.heading) <= 0. => -2.35,
                _ => -0.8,
            };
        let delta = wrap(target - self.heading);
        // In a reversal, take the arc that keeps the face in view.
        let delta = if delta.abs() > 2.2 && (self.heading + delta / 2.).sin() > 0.1 {
            delta - TAU * delta.signum()
        } else {
            delta
        };
        let turn = if action == Fetch(Retrieve::Carry) {
            // Lift before pivoting. The return route turns via the viewer
            // so the toy stays in front of the muzzle on both approaches.
            let yaw = -FRAC_PI_2 + pet.direction * PI * (Retrieve::pivot(t) - 0.5);
            wrap(yaw - self.heading)
        } else {
            (delta * (1. - (-18. * dt).exp())).clamp(-15. * dt, 15. * dt)
        };
        self.heading = wrap(self.heading + turn);
        self.turn += (turn / dt - self.turn) * (1. - (-20. * dt).exp());

        let unit = match action {
            Walk => WALK_SPEED,
            Run => RUN_SPEED,
            Fetch(Retrieve::Carry) => Retrieve::SPEED,
            _ => 0.,
        } / DEFAULT_SCALE;
        let push = (unit - self.speed) * (1. - (-9. * dt).exp());
        self.speed += push;
        let gait = match action {
            Run => (unit / 120.).clamp(2., 3.4),
            Air => 2.6,
            Chase => 3.4,
            _ => (unit / 55.).clamp(1.1, 2.6),
        };
        let previous_x = self.last_x.replace(pet.body.x);
        if let (Appearance::Westie, Some(cycle)) = (self.appearance, DogGait::travel(action, t)) {
            if previous != action || changed {
                self.phase = 0.;
            }
            // Use the displacement from fixed simulation ticks, including
            // short last steps. Screen changes can reset x discontinuously.
            let distance = previous_x
                .map(|x| (x - pet.body.x).abs() / DEFAULT_SCALE)
                .filter(|&dx| dx <= unit * (dt + 0.04))
                .unwrap_or(unit * dt);
            if cycle.elapsed > 0. {
                self.phase = (self.phase + distance / cycle.length).fract();
            }
        } else {
            self.phase = (self.phase + gait * dt).fract();
        }
        self.blink -= dt;
        self.twitch -= dt;
        if self.blink < -0.16 {
            self.blink = rand::rng().random_range(1.8..4.5);
        }
        if self.twitch < -0.25 {
            self.twitch = rand::rng().random_range(2.5..6.);
        }
        let motion = Motion {
            action,
            elapsed: t,
            time: self.age,
            phase: self.phase,
            heading: self.heading,
            push: (push / dt / 2200.).clamp(-1., 1.),
            turn: self.turn,
            blink: self.blink < 0.,
            twitch: (-self.twitch).max(0.),
            gaze: pet.gaze,
            zone: pet.zone,
            sway: pet.sway,
        };
        self.eyes = motion.eyes(self.appearance);
        if changed {
            self.pose = motion.target(self.appearance);
            self.velocity = Pose::default();
        } else {
            self.pose
                .advance(&mut self.velocity, motion, self.appearance, dt);
        }
        self.shadow = if action == Held {
            0.
        } else {
            (1. - pet.body.y / 160.).clamp(0., 1.).powi(2)
        };
    }
}
