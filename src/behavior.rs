//! Deterministic pet simulation. No OS time or handles; tests advance it directly.
use crate::{
    config::{Mode, Settings},
    physics::{Body, PET_MARGIN, STEP, World},
};
use rand::{Rng, SeedableRng, rngs::SmallRng};

pub(crate) const WALK_SPEED: f32 = 91.;
pub(crate) const RUN_SPEED: f32 = 255.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Sit,
    Watch,
    Walk,
    Run,
    Held,
    Air,
    Land,
    Stretch,
    Sleep,
    Wake,
    Purr,
    Meow,
    Roll,
    Bat,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Mew,
    Purr,
}

pub struct Pet {
    pub body: Body,
    pub world: World,
    pub action: Action,
    pub elapsed: f32,
    pub age: f32,
    pub direction: f32,
    pub gaze: [f32; 2],
    pub ball: Option<Body>,
    pub spin: f32,
    pub sound: Option<Sound>,
    pub energy: f32,
    pub curiosity: f32,
    pub trust: f32,
    mode: Mode,
    rng: SmallRng,
    timer: f32,
    accumulator: f32,
    idle: f32,
    goal: f32,
    stay_at: f32,
    resume: f32,
    paw_delay: f32,
    touch_delay: f32,
    strokes: u8,
    greeting: bool,
    forced_sleep: bool,
}

impl Pet {
    pub fn new(world: World, x: f32, mode: Mode, seed: u64) -> Self {
        let mut body = Body::new(x, 112.);
        body.confine(world, PET_MARGIN, 134.);
        body.launch([0., 0.], 1);
        Self {
            body,
            world,
            action: Action::Air,
            mode,
            elapsed: 0.,
            age: 0.,
            direction: 1.,
            gaze: [0.; 2],
            ball: None,
            spin: 0.,
            sound: None,
            energy: 0.92,
            curiosity: 0.5,
            trust: 0.18,
            rng: SmallRng::seed_from_u64(seed),
            timer: 0.,
            accumulator: 0.,
            idle: 0.,
            goal: x,
            stay_at: body.x,
            resume: 0.,
            paw_delay: 0.,
            touch_delay: 0.,
            strokes: 0,
            greeting: mode == Mode::Free,
            forced_sleep: false,
        }
    }

    pub fn resize(&mut self, world: World, x: f32) {
        self.body.x = x;
        self.body.confine(world, PET_MARGIN, 134.);
        self.goal = world.limit(
            self.goal * world.width / self.world.width.max(1.),
            PET_MARGIN,
        );
        self.stay_at = world.limit(
            self.stay_at * world.width / self.world.width.max(1.),
            PET_MARGIN,
        );
        if let Some(ball) = &mut self.ball {
            ball.x *= world.width / self.world.width.max(1.);
            ball.confine(world, 17., 34.);
        }
        self.world = world;
    }

    pub fn resting_x(&self) -> f32 {
        if self.mode == Mode::Stay {
            self.stay_at
        } else {
            self.body.x
        }
    }

    fn start(&mut self, action: Action, duration: f32) {
        self.action = action;
        self.elapsed = 0.;
        self.timer = duration;
    }

    fn rest(&mut self) {
        let duration = self.rng.random_range(4.0..12.);
        self.start(Action::Sit, duration);
    }

    pub fn set_mode(&mut self, mode: Mode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        self.idle = 0.;
        self.forced_sleep = false;
        self.greeting = false;
        self.resume = 0.;
        if mode == Mode::Stay {
            self.stay_at = self.body.x;
        }
        if mode == Mode::Quiet {
            self.ball = None;
            self.sound = None;
            self.body.vx = 0.;
        }
        if self.action == Action::Sleep && mode != Mode::Quiet {
            self.wake();
        } else if !matches!(self.action, Action::Air | Action::Held) {
            if mode == Mode::Quiet {
                self.sleep();
            } else {
                self.rest();
            }
        }
    }

    pub fn hold(&mut self) {
        if self.action != Action::Held {
            self.greeting = false;
            self.forced_sleep = false;
            self.start(Action::Held, 0.);
        }
    }

    pub fn drop_at(&mut self, x: f32, y: f32, velocity: [f32; 2]) {
        self.body = Body::new(x, y);
        self.body.confine(self.world, PET_MARGIN, 134.);
        self.body.launch(velocity, 1);
        self.stay_at = self.body.x;
        self.resume = 3.;
        self.idle = 0.;
        self.greeting = false;
        self.forced_sleep = false;
        self.start(Action::Air, 0.);
    }

    pub fn recall(&mut self, x: f32) {
        self.ball = None;
        self.drop_at(x, 105., [0.; 2]);
        self.greeting = self.mode == Mode::Free;
    }

    pub fn sleep(&mut self) {
        if matches!(self.action, Action::Held) {
            return;
        }
        self.ball = None;
        self.forced_sleep = true;
        if self.action != Action::Air {
            self.start(Action::Sleep, 0.);
        }
    }

    pub fn wake(&mut self) {
        if self.mode == Mode::Quiet {
            return;
        }
        self.idle = 0.;
        self.forced_sleep = false;
        self.energy = self.energy.max(0.6);
        if self.action == Action::Sleep {
            self.start(Action::Wake, 0.9);
        }
    }

    pub fn touch(&mut self, stroke: bool) {
        if self.mode == Mode::Quiet || matches!(self.action, Action::Held | Action::Air) {
            return;
        }
        self.idle = 0.;
        self.trust = (self.trust + 0.04).min(1.);
        if self.action == Action::Sleep {
            self.wake();
            return;
        }
        if self.touch_delay <= 0. {
            self.strokes = 0;
        }
        self.strokes = self.strokes.saturating_add(1);
        self.touch_delay = 1.5;
        if self.strokes >= 3 || stroke {
            if self.action != Action::Purr {
                self.sound = Some(Sound::Purr);
            }
            self.start(Action::Purr, 2.);
        } else {
            self.sound = Some(Sound::Mew);
            self.start(Action::Meow, 1.1);
        }
    }

    pub fn jump(&mut self) {
        if self.mode == Mode::Quiet || matches!(self.action, Action::Held | Action::Air) {
            return;
        }
        self.wake();
        self.body.launch([0., 540.], 0);
        self.start(Action::Air, 0.);
    }

    pub fn roll(&mut self) {
        if self.mode != Mode::Quiet && !matches!(self.action, Action::Held | Action::Air) {
            self.wake();
            self.start(Action::Roll, std::f32::consts::TAU / 5.);
        }
    }

    pub fn toggle_ball(&mut self) {
        if self.mode == Mode::Quiet {
            return;
        }
        if self.ball.take().is_some() {
            if matches!(self.action, Action::Walk | Action::Run) {
                self.rest();
            }
            return;
        }
        self.wake();
        let sign = if self.body.x > self.world.width * 0.5 {
            -1.
        } else {
            1.
        };
        let mut ball = Body::new(self.world.limit(self.body.x + sign * 125., 17.), 95.);
        ball.launch([sign * 165., 180.], 4);
        self.ball = Some(ball);
        self.paw_delay = 0.45;
        self.greeting = false;
    }

    pub fn throw_ball(&mut self, x: f32, y: f32, velocity: [f32; 2]) {
        let mut ball = Body::new(x, y);
        ball.confine(self.world, 17., 34.);
        ball.launch(velocity, 5);
        self.ball = Some(ball);
        self.paw_delay = 0.4;
    }

    fn choose(&mut self, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.curiosity = self.rng.random_range(0.1..1.);
        let roll = self.rng.random_range(0..100);
        let walk = match settings.activity {
            1 => 15,
            3 => 55,
            _ => 35,
        };
        match roll {
            0..10 => self.start(Action::Stretch, 1.3),
            10..20 => self.start(Action::Watch, 2.7),
            _ if roll < 20 + walk && self.mode == Mode::Free => {
                let mut x = self.body.x + self.rng.random_range(-385.0..385.);
                if let Some([px, _]) = cursor
                    && self.curiosity > 0.95 - self.trust * 0.24
                {
                    x = px + if px > self.body.x { -105. } else { 105. };
                }
                self.walk_to(x, settings.activity == 3 && self.curiosity > 0.55);
            }
            _ => self.rest(),
        }
    }

    fn walk_to(&mut self, x: f32, run: bool) {
        self.goal = self.world.limit(x, PET_MARGIN);
        if (self.body.x - self.goal).abs() < 3. {
            self.rest();
            return;
        }
        let action = if run { Action::Run } else { Action::Walk };
        if self.action != action {
            self.start(action, 0.);
        }
    }

    fn play(&mut self) {
        let Some(ball) = self.ball else {
            return;
        };
        let dx = ball.x - self.body.x;
        // A stretched paw projects to about 31 units, the ball radius is 17.
        if dx.abs() > 49. {
            self.walk_to(ball.x - dx.signum() * 40., dx.abs() > 210.);
        } else if ball.y < 30. && self.paw_delay <= 0. {
            self.direction = dx.signum();
            self.start(Action::Bat, 0.42);
            self.paw_delay = 1.3;
        } else if matches!(self.action, Action::Walk | Action::Run) {
            self.rest();
        }
    }

    fn hit_ball(&mut self) {
        let Some(ball) = &mut self.ball else {
            return;
        };
        // A quick throw can already be out of reach by the time the paw lands.
        if (ball.x - self.body.x).abs() > 52. || ball.y > 36. {
            return;
        }
        let sign = if self.body.x < 190. {
            1.
        } else if self.body.x > self.world.width - 190. {
            -1.
        } else {
            self.direction
        };
        let speed = self.rng.random_range(220.0..420.);
        ball.launch([speed * sign, self.rng.random_range(175.0..310.)], 3);
    }

    fn step(&mut self, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.elapsed += STEP;
        self.timer -= STEP;
        self.resume -= STEP;
        self.touch_delay -= STEP;
        self.paw_delay -= STEP;
        if let Some(ball) = &mut self.ball {
            ball.step(self.world, true);
            self.spin = (self.spin + ball.vx * STEP / 17.).rem_euclid(std::f32::consts::TAU);
        }
        // Start the impulse on the same frame as the projected impact lines.
        if self.action == Action::Bat && self.elapsed >= 0.09 && self.elapsed - STEP < 0.09 {
            self.hit_ball();
        }
        match self.action {
            Action::Held => return,
            Action::Air => {
                if self.body.step(self.world, false) {
                    self.stay_at = self.body.x;
                    self.start(Action::Land, 0.23);
                }
                return;
            }
            _ => {}
        }
        if self.mode == Mode::Quiet || self.forced_sleep {
            if self.action != Action::Sleep {
                self.start(Action::Sleep, 0.);
            }
            return;
        }
        if self.action == Action::Sleep {
            self.energy = (self.energy + STEP / 75.).min(1.);
            if self.elapsed >= 65. && self.energy >= 0.98 {
                self.wake();
            }
            return;
        }
        if self.action == Action::Land && self.timer <= 0. {
            if self.greeting && self.mode == Mode::Free {
                self.start(Action::Watch, 1.45);
            } else {
                self.rest();
            }
        }
        if self.action == Action::Watch
            && self.greeting
            && self.mode == Mode::Free
            && self.timer <= 0.
        {
            self.greeting = false;
            let dx = if self.body.x < self.world.width / 2. {
                105.
            } else {
                -105.
            };
            self.walk_to(self.body.x + dx, false);
        }
        if self.action == Action::Wake && self.timer <= 0. {
            self.rest();
        }
        if !matches!(self.action, Action::Sit | Action::Walk | Action::Run) {
            if self.timer > 0. {
                return;
            }
            self.rest();
        }
        let sleepy_after = settings.sleep_minutes as f32 * 60.;
        self.idle += STEP;
        self.energy = (self.energy - STEP * 0.88 / sleepy_after).max(0.);
        if self.ball.is_some() {
            self.idle = 0.;
            self.play();
        } else if self.mode == Mode::Stay && self.body.x != self.stay_at {
            let d = (self.body.x - self.stay_at).abs();
            if d < 3. {
                self.body.x = self.stay_at;
                self.rest();
            } else {
                self.walk_to(self.stay_at, d > 260.);
            }
        } else if self.mode == Mode::Follow {
            if self.resume <= 0. {
                if let Some([x, _]) = cursor {
                    let dx = x - self.body.x;
                    if dx.abs() > 104. {
                        self.walk_to(x - dx.signum() * 90., dx.abs() > 260.);
                    } else if dx.abs() < 88. && matches!(self.action, Action::Walk | Action::Run) {
                        self.rest();
                    }
                } else if matches!(self.action, Action::Walk | Action::Run) {
                    self.rest();
                }
            }
        } else if self.idle >= sleepy_after && self.energy < 0.25 {
            self.start(Action::Sleep, 0.);
            return;
        } else if self.action == Action::Sit && self.timer <= 0. {
            self.choose(settings, cursor);
        }
        if matches!(self.action, Action::Walk | Action::Run) {
            let speed = if self.action == Action::Run {
                RUN_SPEED
            } else {
                WALK_SPEED
            };
            let delta = self.goal - self.body.x;
            let dist = delta.abs().min(speed * STEP);
            self.direction = delta.signum();
            self.body.x += dist * self.direction;
            if delta.abs() <= dist {
                self.rest();
            }
        }
    }

    pub fn tick(&mut self, dt: f32, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.set_mode(settings.mode);
        if dt > 1.0 {
            self.accumulator = 0.;
            return;
        }
        let dt = dt.clamp(0., 0.25);
        self.age = (self.age + dt).rem_euclid(3600.);
        let target = self.ball.map(|b| [b.x, b.y + 17.]).or(cursor);
        let desired = if self.action == Action::Sleep {
            [0., 0.]
        } else if let Some([x, y]) = target {
            let dx = x - self.body.x;
            let dy = self.body.y + 58. - y;
            let near = (1. - (dx.hypot(dy) - 80.) / 125.).clamp(0., 1.);
            [dx / 82. * near, dy / 75. * near]
        } else {
            [0., 0.]
        };
        for (v, goal) in self.gaze.iter_mut().zip(desired) {
            *v += (goal.clamp(-1., 1.) - *v) * (1. - (-dt * 12.).exp());
        }
        // When idle, elapsed time still needs to progress at real speed even
        // with a slow frame clock. Bound catch-up specifically for motion.
        let moving =
            matches!(self.action, Action::Air | Action::Run | Action::Walk) || self.ball.is_some();
        self.accumulator += if moving { dt.min(STEP * 8.) } else { dt };
        while self.accumulator + 1e-7 >= STEP {
            self.accumulator -= STEP;
            self.step(settings, cursor);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn startup(mode: Mode) -> (Pet, Settings) {
        let settings = Settings {
            mode,
            ..Default::default()
        };
        let world = World {
            width: 1200.,
            height: 550.,
        };
        (Pet::new(world, 500., mode, 5), settings)
    }
    fn run(p: &mut Pet, s: &Settings, seconds: f32) {
        for _ in 0..(seconds * 60.) as usize {
            p.tick(1. / 60., s, Some([220., 100.]));
        }
    }
    #[test]
    fn free_lands_then_explores_and_stays_in_bounds() {
        let (mut p, s) = startup(Mode::Free);
        run(&mut p, &s, 4.);
        assert_eq!(p.body.y, 0.);
        assert!((p.body.x - 605.).abs() < 0.01);
        for _ in 0..240 {
            run(&mut p, &s, 1.);
            assert!((PET_MARGIN..=1200. - PET_MARGIN).contains(&p.body.x));
        }
    }
    #[test]
    fn stay_sleeps_on_time_manual_sleep_requires_wake() {
        let (mut p, mut s) = startup(Mode::Stay);
        s.sleep_minutes = 1;
        run(&mut p, &s, 67.);
        assert_eq!(p.action, Action::Sleep);
        assert_eq!(p.body.x, 500.);
        p.touch(false);
        assert_eq!(p.action, Action::Wake);
        p.sleep();
        run(&mut p, &s, 200.);
        assert_eq!(p.action, Action::Sleep);
        p.wake();
        run(&mut p, &s, 1.);
        // Midnight's wake pose includes its stretch.
        assert_eq!(p.action, Action::Sit);
    }
    #[test]
    fn follow_stops_and_respects_drag_pause() {
        let (mut p, s) = startup(Mode::Follow);
        run(&mut p, &s, 5.);
        assert!((p.body.x - 310.).abs() < 1.);
        p.hold();
        run(&mut p, &s, 1.);
        assert_eq!(p.action, Action::Held);
        p.drop_at(900., 60., [0.; 2]);
        run(&mut p, &s, 2.9);
        assert_eq!(p.body.x, 900.);
        run(&mut p, &s, 2.);
        assert!(p.body.x < 700.);
    }
    #[test]
    fn gestures_yarn_and_quiet_priority() {
        let (mut p, mut s) = startup(Mode::Stay);
        run(&mut p, &s, 1.);
        for _ in 0..3 {
            p.touch(false);
        }
        assert_eq!(p.sound.take(), Some(Sound::Purr));
        run(&mut p, &s, 3.);
        p.roll();
        assert_eq!(p.action, Action::Roll);
        p.jump();
        assert_eq!(p.action, Action::Air);
        run(&mut p, &s, 2.);
        p.toggle_ball();
        p.throw_ball(551., 0., [0.; 2]);
        run(&mut p, &s, 0.5);
        assert_eq!(p.action, Action::Bat);
        s.mode = Mode::Quiet;
        run(&mut p, &s, 1.);
        p.touch(true);
        p.toggle_ball();
        p.jump();
        assert_eq!(p.action, Action::Sleep);
        assert!(p.ball.is_none() && p.sound.is_none());
    }
    #[test]
    fn long_frame_does_not_teleport() {
        let (mut p, s) = startup(Mode::Free);
        let old = p.body;
        p.tick(90., &s, None);
        assert_eq!(p.body, old);
        p.tick(0.9, &s, None);
        assert!((p.body.y - old.y).abs() < 5.);
        p.resize(
            World {
                width: 305.,
                height: 156.,
            },
            400.,
        );
        assert!(p.body.x <= 305. - PET_MARGIN && p.body.y <= 22.);
    }

    #[test]
    fn stay_never_takes_the_free_mode_greeting_walk() {
        let (template, settings) = startup(Mode::Stay);
        for seed in 0..24 {
            let mut p = Pet::new(template.world, 510., Mode::Stay, seed);
            run(&mut p, &settings, 150.);
            assert_eq!(p.body.x, 510., "after startup, seed {seed}");
            p.recall(600.);
            run(&mut p, &settings, 150.);
            assert_eq!(p.body.x, 600., "after recall, seed {seed}");
        }
    }

    #[test]
    fn stay_returns_home_after_play_and_a_drag_moves_home() {
        let (mut p, s) = startup(Mode::Stay);
        run(&mut p, &s, 1.);
        p.toggle_ball();
        run(&mut p, &s, 2.);
        assert!((p.body.x - 500.).abs() > 10.);
        p.toggle_ball();
        run(&mut p, &s, 10.);
        assert!((p.body.x - 500.).abs() < 1.);
        p.toggle_ball();
        p.hold();
        p.drop_at(700., 55., [0., 0.]);
        run(&mut p, &s, 3.);
        p.toggle_ball();
        run(&mut p, &s, 10.);
        assert!((p.body.x - 700.).abs() < 1.);
    }
}
