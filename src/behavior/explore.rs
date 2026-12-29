//! Motion relative to the top of a window. Opaque identifiers only live in
//! this session. The platform layer supplies visible, foot-safe intervals.
use super::{Action, Mode, Pet, Rng, STEP, World};
use crate::physics::{GRAVITY, PET_MARGIN};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    pub id: usize,
    pub origin: f32,
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

#[derive(Clone, Copy)]
struct Leap {
    from: [f32; 2],
    to: f32,
    duration: f32,
    time: f32,
}

pub(super) struct Travel {
    pub ledge: Option<Ledge>,
    leap: Option<Leap>,
    pub cooldown: f32,
    pub cross: Option<bool>,
    pub peek: bool,
}

impl Default for Travel {
    fn default() -> Self {
        Self {
            ledge: None,
            leap: None,
            cooldown: 8.,
            cross: None,
            peek: false,
        }
    }
}

impl Travel {
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

impl Pet {
    pub fn on_ledge(&self) -> bool {
        self.travel.ledge.is_some()
    }

    pub fn ready_to_explore(&self) -> bool {
        self.mode == Mode::Free
            && !self.focused
            && !self.greeting
            && self.ball.is_none()
            && self.travel.cooldown <= 0.
            && self.travel.cross.is_none()
            && self.energy > 0.18
            && self.detour <= 0.
            && self.action == Action::Sit
    }

    /// Use one physics stepper for the entire path. A moving destination
    /// adjusts the endpoint without changing the launch point or duration.
    fn begin_leap(&mut self, ledge: Ledge) {
        let from = [self.body.x, self.body.y];
        let to = self.body.x.clamp(ledge.left, ledge.right);
        let top = (from[1].max(ledge.y) + 52.).min(self.world.height - 112.);
        let travel_time = |y: f32| (2. * (top - y).max(0.) / GRAVITY).sqrt();
        let duration = (travel_time(from[1]) + travel_time(ledge.y)).max(0.42);
        self.travel.ledge = Some(ledge);
        self.travel.leap = Some(Leap {
            from,
            to,
            duration,
            time: 0.,
        });
        self.travel.cooldown = self.rng.random_range(22.0..42.0);
        self.direction = if to < from[0] { -1. } else { 1. };
        self.greeting = false;
        self.startled = false;
        self.start(Action::Air, 0.);
    }

    pub(super) fn flight_step(&mut self) -> bool {
        let (Some(ledge), Some(jump)) = (self.travel.ledge, &mut self.travel.leap) else {
            return false;
        };
        jump.time = (jump.time + STEP).min(jump.duration);
        let t = jump.time / jump.duration;
        let [x, y] = jump.from;
        let curve = 0.5 * GRAVITY * jump.duration.powi(2);
        self.body.x = x + t * (jump.to - x);
        self.body.y = (y + t * (ledge.y - y) + curve * t * (1. - t)).min(self.world.height - 104.);
        self.body.vx = (jump.to - x) / jump.duration;
        self.body.vy = (ledge.y - y + curve * (1. - 2. * t)) / jump.duration;
        if t >= 1. {
            self.body.x = jump.to;
            self.body.y = ledge.y;
            self.travel.leap = None;
            self.body.launch([0.; 2], 0);
            self.start(Action::Land, 0.23);
        }
        true
    }

    pub fn leave_ledge(&mut self) {
        if !self.on_ledge() {
            return;
        }
        let vx = self.body.vx.clamp(-120., 120.);
        self.travel.clear();
        self.body.launch([vx, self.body.vy.min(0.)], 0);
        self.start(Action::Air, 0.);
    }

    /// Shift with a window, clamp when resized, drop when covered or gone.
    pub fn follow_ledge(&mut self, visible: &[Ledge]) {
        let Some(old) = self.travel.ledge else {
            return;
        };
        let at = self.travel.leap.map_or(self.body.x, |leap| leap.to);
        let relative = at - old.origin;
        let distance = |ledge: &Ledge| {
            let x = ledge.origin + relative;
            (x - x.clamp(ledge.left, ledge.right)).abs()
        };
        let closest = visible
            .iter()
            .filter(|l| l.id == old.id)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        let Some(&ledge) = closest.filter(|l| distance(l) < 96.) else {
            self.leave_ledge();
            return;
        };
        let x = (relative + ledge.origin).clamp(ledge.left, ledge.right);
        if let Some(leap) = &mut self.travel.leap {
            leap.to = x;
        } else {
            self.body.x = x;
            self.body.y = ledge.y;
            self.goal = (self.goal + ledge.origin - old.origin).clamp(ledge.left, ledge.right);
        }
        self.travel.ledge = Some(ledge);
    }

    pub fn explore(&mut self, visible: &[Ledge], requested: bool) -> bool {
        if self.mode != Mode::Free
            || self.ball.is_some()
            || self.travel.cross.is_some()
            || matches!(self.action, Action::Held | Action::Air | Action::Sleep)
            || (!requested && !self.ready_to_explore())
        {
            return false;
        }
        let current = self.travel.ledge;
        let distance = |l: &Ledge| {
            let dx = self.body.x - self.body.x.clamp(l.left, l.right);
            dx.hypot((l.y - self.body.y) * 0.45)
        };
        let candidate = visible
            .iter()
            .filter(|l| current.is_none_or(|c| c.id != l.id))
            .filter(|l| distance(l) < 650.)
            .min_by(|a, b| distance(a).total_cmp(&distance(b)));
        if let Some(&ledge) = candidate
            && (requested || current.is_none() || self.rng.random_bool(0.64))
        {
            self.begin_leap(ledge);
            true
        } else {
            if current.is_some() {
                self.leave_ledge();
            }
            self.travel.cooldown = 12.;
            false
        }
    }

    pub fn peek(&mut self) {
        if self.mode != Mode::Free
            || self.action != Action::Sit
            || self.ball.is_some()
            || self.on_ledge()
        {
            return;
        }
        let left = self.body.x < self.world.width * 0.5;
        let x = if left {
            PET_MARGIN
        } else {
            self.world.width - PET_MARGIN
        };
        self.travel.cooldown = 30.;
        if (self.body.x - x).abs() < 3. {
            self.direction = if left { 1. } else { -1. };
            self.start(Action::Peek, 3.35);
        } else {
            self.walk_to(x, (self.body.x - x).abs() > 340.);
            self.travel.peek = true;
        }
    }

    pub fn crossing(&self) -> Option<bool> {
        self.travel.cross
    }

    pub fn begin_crossing(&mut self, x: f32) -> bool {
        if self.focused
            || self.on_ledge()
            || self.ball.is_some()
            || self.resume > 0.
            || !matches!(self.mode, Mode::Free | Mode::Follow)
            || !matches!(
                self.action,
                Action::Sit | Action::Watch | Action::Walk | Action::Run
            )
        {
            return false;
        }
        self.greeting = false;
        let right = x > self.body.x;
        self.start(Action::Run, 0.);
        self.travel.peek = false;
        self.travel.cross = Some(right);
        self.direction = if right { 1. } else { -1. };
        self.goal = self.world.limit(x, PET_MARGIN);
        true
    }

    pub fn at_exit(&self) -> bool {
        self.travel.cross.is_some() && (self.body.x - self.goal).abs() < 0.01
    }

    pub fn stop_crossing(&mut self) {
        if self.travel.cross.take().is_some() {
            self.rest();
        }
    }

    pub fn enter_screen(&mut self, world: World, x: f32) {
        let Some(right) = self.travel.cross.take() else {
            return;
        };
        self.world = world;
        self.travel.clear();
        self.resume = 0.7;
        self.body.x = world.limit(x, PET_MARGIN);
        self.body.y = 0.;
        let dir = if right { 1. } else { -1. };
        self.direction = dir;
        self.walk_to(self.body.x + dir * 118., true);
    }
}
