//! Deterministic pet simulation. No OS time or handles; tests advance it directly.
use crate::{
    config::{Appearance, Mode, Settings},
    interaction::{Pointer, Zone},
    physics::{Body, PET_MARGIN, STEP, World},
    routine::{self, Routines, Sequence},
};
use rand::{Rng, SeedableRng, rngs::SmallRng};

mod canine;
mod explore;
pub use canine::{Retrieve, Trick};
pub use explore::Ledge;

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
    Lick,
    Wash,
    Loaf,
    Belly,
    Yawn,
    Doze,
    Tilt,
    Chase,
    Pounce,
    Startle,
    Nuzzle,
    Reach,
    Flinch,
    Stalk,
    Drape,
    Peek,
    Hello,
    Knead,
    Dog(Trick),
    Fetch(Retrieve),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Mew,
    Purr,
    Dog(Trick),
}

pub struct Pet {
    pub body: Body,
    pub world: World,
    pub action: Action,
    pub elapsed: f32,
    pub age: f32,
    pub direction: f32,
    pub gaze: [f32; 2],
    pub zone: Zone,
    pub sway: f32,
    pub pointer: Pointer,
    pub ball: Option<Body>,
    ball_held: bool,
    fetch_from: Option<f32>,
    interest: f32,
    pub spin: f32,
    pub sound: Option<Sound>,
    pending_sound: Option<(f32, Sound)>,
    appearance: Appearance,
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
    startled: bool,
    bedtime: bool,
    routines: Routines,
    travel: explore::Travel,
    detour: f32,
    focused: bool,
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
            zone: Zone::Head,
            pointer: Pointer::default(),
            sway: 0.,
            ball: None,
            ball_held: false,
            fetch_from: None,
            interest: 0.,
            spin: 0.,
            sound: None,
            pending_sound: None,
            appearance: Appearance::default(),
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
            startled: false,
            bedtime: false,
            routines: Routines::default(),
            travel: explore::Travel::default(),
            detour: 0.,
            focused: false,
        }
    }

    pub fn resize(&mut self, world: World, x: f32) {
        self.leave_ledge();
        self.stop_crossing();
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
        if let Some(x) = &mut self.fetch_from {
            *x = world.limit(*x * world.width / self.world.width.max(1.), PET_MARGIN);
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
        self.routines.clear();
        if !matches!(action, Action::Air | Action::Land | Action::Watch) {
            self.greeting = false;
        }
        if !matches!(action, Action::Walk | Action::Run) {
            self.travel.cross = None;
            self.travel.peek = false;
        }
        self.beat((action, duration));
    }

    fn routine(&mut self, steps: Sequence) {
        let first = self.routines.begin(steps);
        self.beat(first);
    }

    fn beat(&mut self, (action, duration): (Action, f32)) {
        self.clear_sounds();
        if matches!(action, Action::Dog(_)) {
            self.zone = Zone::Head;
        }
        self.action = action;
        self.elapsed = 0.;
        self.timer = duration;
    }

    pub fn clear_sounds(&mut self) {
        self.sound = None;
        self.pending_sound = None;
    }

    pub fn appearance(&self) -> Appearance {
        self.appearance
    }

    /// Change the repertoire before handling input. Keep physical motion,
    /// support, play, sleep and companionship intact across a coat change.
    pub fn set_appearance(&mut self, appearance: Appearance) {
        if self.appearance == appearance {
            return;
        }
        self.appearance = appearance;
        self.fetch_from = None;
        self.clear_sounds();
        self.strokes = 0;
        self.touch_delay = 0.;
        self.routines = Routines::default();
        if matches!(
            self.action,
            Action::Dog(_)
                | Action::Fetch(_)
                | Action::Lick
                | Action::Wash
                | Action::Knead
                | Action::Meow
                | Action::Purr
        ) {
            self.rest();
        }
    }

    fn reset_idle(&mut self) {
        self.idle = 0.;
        self.bedtime = false;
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
        self.detour = 0.;
        self.leave_ledge();
        self.stop_crossing();
        self.pointer = Pointer::default();
        self.reset_idle();
        self.startled = false;
        self.forced_sleep = false;
        self.greeting = false;
        self.resume = 0.;
        if mode == Mode::Stay {
            self.stay_at = self.body.x;
        }
        if mode == Mode::Quiet {
            self.clear_ball();
            self.clear_sounds();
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
        self.detour = 0.;
        if self.action != Action::Held {
            self.travel.clear();
            self.greeting = false;
            self.forced_sleep = false;
            self.start(Action::Held, 0.);
        }
    }

    pub fn drop_at(&mut self, x: f32, y: f32, velocity: [f32; 2]) {
        self.detour = 0.;
        self.travel.clear();
        self.body = Body::new(x, y);
        self.body.confine(self.world, PET_MARGIN, 134.);
        self.body.launch(velocity, 1);
        self.startled = velocity[0].hypot(velocity[1]) > 850.;
        self.stay_at = self.body.x;
        self.resume = 3.;
        self.reset_idle();
        self.greeting = false;
        self.forced_sleep = false;
        self.start(Action::Air, 0.);
    }

    pub fn recall(&mut self, x: f32) {
        self.clear_ball();
        self.drop_at(x, 105., [0.; 2]);
        self.greeting = self.mode == Mode::Free;
    }

    pub fn sleep(&mut self) {
        if matches!(self.action, Action::Held) {
            return;
        }
        self.clear_ball();
        self.forced_sleep = true;
        if self.action != Action::Air {
            self.start(Action::Sleep, 0.);
        }
    }

    pub fn wake(&mut self) {
        if self.mode == Mode::Quiet {
            return;
        }
        self.reset_idle();
        self.forced_sleep = false;
        self.energy = self.energy.max(0.6);
        if self.action == Action::Sleep {
            self.start(Action::Wake, 0.9);
        }
    }

    pub(crate) fn greet(&mut self, playful: bool) -> bool {
        if self.focused {
            return false;
        }
        if self.appearance == Appearance::Westie {
            self.routine(if playful || self.trust >= 0.68 {
                routine::DOG_WELCOME
            } else {
                routine::DOG_HELLO
            });
        } else if self.trust >= 0.68 {
            self.routine(&[(Action::Hello, 1.46), (Action::Knead, 2.5)]);
        } else if playful {
            self.routine(&[(Action::Hello, 1.46), (Action::Tilt, 1.3)]);
        } else {
            self.start(Action::Hello, 1.46);
        }
        true
    }

    pub fn touch(&mut self, stroke: bool) {
        self.touch_at(Zone::Head, stroke);
    }

    pub fn touch_at(&mut self, zone: Zone, stroke: bool) {
        if self.mode == Mode::Quiet || matches!(self.action, Action::Held | Action::Air) {
            return;
        }
        if zone == Zone::Yarn {
            self.toss_again();
            return;
        }
        self.detour = 0.;
        // Tapping another part of a dog requests a different trick. Keep
        // continuous rubs together even when they cross a zone boundary.
        if self.touch_delay <= 0.
            || (self.appearance == Appearance::Westie && !stroke && zone != self.zone)
        {
            self.strokes = 0;
        }
        self.zone = zone;
        self.greeting = false;
        self.reset_idle();
        if self.touch_delay <= 0. {
            self.trust = (self.trust + if stroke { 0.024 } else { 0.012 }).min(1.);
        }
        if self.action == Action::Sleep {
            self.wake();
            return;
        }
        self.strokes = self.strokes.saturating_add(1);
        self.touch_delay = 1.5;
        let petting = self.strokes >= 3 || stroke;
        if self.appearance == Appearance::Westie {
            self.dog_touch(zone, petting);
        } else if petting {
            let first = self.action != Action::Purr || self.sound == Some(Sound::Purr);
            self.start(Action::Purr, 2.);
            if first {
                self.sound = Some(Sound::Purr);
            }
        } else {
            self.start(Action::Meow, 1.1);
            self.sound = Some(Sound::Mew);
        }
    }

    pub fn jump(&mut self) {
        if self.mode == Mode::Quiet || matches!(self.action, Action::Held | Action::Air) {
            return;
        }
        self.wake();
        self.greeting = false;
        self.travel.clear();
        self.startled = false;
        self.body.launch([0., 540.], 0);
        self.start(Action::Air, 0.);
    }

    pub fn roll(&mut self) {
        if self.mode != Mode::Quiet && !matches!(self.action, Action::Held | Action::Air) {
            self.wake();
            self.start(Action::Roll, std::f32::consts::TAU / 5.);
        }
    }

    fn clear_ball(&mut self) {
        self.ball = None;
        self.ball_held = false;
        self.fetch_from = None;
    }

    pub fn toggle_ball(&mut self) {
        if self.mode == Mode::Quiet {
            return;
        }
        if self.ball.is_some() {
            self.clear_ball();
            if matches!(
                self.action,
                Action::Walk
                    | Action::Run
                    | Action::Reach
                    | Action::Stalk
                    | Action::Bat
                    | Action::Fetch(_)
                    | Action::Pounce
            ) {
                self.rest();
            }
            return;
        }
        self.wake();
        self.leave_ledge();
        self.stop_crossing();
        let sign = if self.body.x > self.world.width * 0.5 {
            -1.
        } else {
            1.
        };
        self.launch_ball(self.body.x + sign * 125., 95., [sign * 165., 180.], 4);
        if !matches!(self.action, Action::Held | Action::Air | Action::Wake) {
            self.rest();
        }
        self.paw_delay = 0.45;
        self.greeting = false;
    }

    pub fn throw_ball(&mut self, x: f32, y: f32, velocity: [f32; 2]) {
        if self.mode == Mode::Quiet || self.forced_sleep {
            return;
        }
        self.launch_ball(x, y, velocity, 5);
        self.paw_delay = 0.4;
        if matches!(
            self.action,
            Action::Reach | Action::Stalk | Action::Fetch(_)
        ) {
            self.start(Action::Stalk, 0.22);
        }
    }

    fn launch_ball(&mut self, x: f32, y: f32, velocity: [f32; 2], bounces: u8) {
        self.ball_held = false;
        self.renew_interest();
        self.fetch_from = (self.appearance == Appearance::Westie).then_some(self.body.x);
        let mut ball = Body::new(x, y);
        ball.confine(self.world, 17., 34.);
        ball.launch(velocity, bounces);
        self.ball = Some(ball);
    }

    pub fn toss_again(&mut self) {
        if let Some(ball) = self.ball {
            let sign = if ball.x < self.world.width * 0.5 {
                1.
            } else {
                -1.
            };
            self.throw_ball(ball.x, ball.y, [315. * sign, 465.]);
        }
    }

    fn renew_interest(&mut self) {
        // Only the user renews a play session. Self-generated bounces and
        // paw hits must never keep a forgotten ball alive indefinitely.
        self.interest = 35. + self.energy * 28. + self.trust * 12.;
    }

    pub fn grip_ball(&mut self, position: Option<[f32; 2]>) {
        self.ball_held = self.ball.is_some() && position.is_some();
        if let (Some(ball), Some([x, y])) = (&mut self.ball, position) {
            self.fetch_from = None;
            *ball = Body::new(x, y.max(0.));
            self.renew_interest();
        }
    }

    fn choose(&mut self, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.curiosity = self.rng.random_range(0.1..1.);
        if settings.remember && settings.memory.likes_play() {
            self.curiosity = (self.curiosity + 0.18).min(1.);
        }
        let roll = self.rng.random_range(0..100);
        let walk = match settings.activity {
            1 => 15,
            3 => 55,
            _ => 35,
        };
        match roll {
            87..=98 if self.trust >= 0.68 && !self.on_ledge() => {
                if self.appearance == Appearance::Westie {
                    self.routine(routine::DOG_HELLO);
                } else {
                    self.start(Action::Knead, 2.6);
                }
            }
            _ if self.on_ledge() && roll < 30 => self.start(Action::Drape, 6.5),
            _ if self.on_ledge() && roll < 63 => {
                let ledge = self.travel.ledge.unwrap();
                let x = if self.body.x < (ledge.left + ledge.right) * 0.5 {
                    ledge.right
                } else {
                    ledge.left
                };
                self.walk_to(x, false);
            }
            _ if roll < walk && self.mode == Mode::Free && self.energy > 0.15 => {
                let mut x = self.body.x + self.rng.random_range(-385.0..385.);
                if let Some([px, _]) = cursor
                    && self.curiosity > 0.95 - self.trust * 0.24
                {
                    x = px + if px > self.body.x { -105. } else { 105. };
                }
                self.walk_to(x, settings.activity == 3 && self.curiosity > 0.55);
            }
            85.. => self.rest(),
            _ => {
                let steps = self.routines.choose(
                    &mut self.rng,
                    self.energy,
                    self.trust,
                    self.curiosity,
                    settings,
                );
                self.routine(steps);
            }
        }
    }

    fn walk_to(&mut self, x: f32, run: bool) {
        self.goal = self.world.limit(x, PET_MARGIN);
        if let Some(ledge) = self.travel.ledge {
            self.goal = self.goal.clamp(ledge.left, ledge.right);
        }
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
        if self.interest <= 4. {
            if self.action != Action::Sit {
                self.rest();
            }
            return;
        }
        if self.try_retrieve(ball) {
            return;
        }
        // A slow ball a short spring away invites a crouch and two-paw
        // pounce. Commit to the landing point so moving a toy can foil it.
        if (66.0..=156.).contains(&dx.abs())
            && ball.y <= 20.
            && ball.vx.abs() <= 85.
            && self.energy > 0.15
            && self.paw_delay <= 0.
            && self.interest > 10.
        {
            self.direction = dx.signum();
            let reach = if self.fetch_goal(ball.x).is_some() {
                Retrieve::REACH
            } else {
                34.
            };
            self.goal = self
                .world
                .limit(ball.x - self.direction * reach, PET_MARGIN);
            self.start(Action::Pounce, 1.27);
            self.paw_delay = 2.1;
        } else if dx.abs() > 49. {
            // A stretched paw projects to about 31 units, the ball radius is 17.
            let lead = (ball.vx * 0.14).clamp(-40., 40.);
            let goal = ball.x + lead - dx.signum() * 40.;
            self.walk_to(goal, dx.abs() > 210. && self.interest > 10.);
        } else if ball.y < 30. && self.paw_delay <= 0. {
            self.direction = dx.signum();
            self.start(Action::Bat, 0.42);
            self.paw_delay = 1.3;
        } else if matches!(self.action, Action::Walk | Action::Run) {
            self.rest();
        }
    }

    fn hit_ball(&mut self) {
        let Some(mut ball) = self.ball else {
            return;
        };
        // A quick throw can already be out of reach by the time the paw lands.
        if self.fetch_goal(ball.x).is_some() || (ball.x - self.body.x).abs() > 52. || ball.y > 36. {
            return;
        }
        self.fetch_from = None;
        let sign = if self.body.x < 190. {
            1.
        } else if self.body.x > self.world.width - 190. {
            -1.
        } else {
            self.direction
        };
        let speed = self.rng.random_range(220.0..420.);
        ball.launch([speed * sign, self.rng.random_range(175.0..310.)], 3);
        self.ball = Some(ball);
    }

    fn step(&mut self, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.elapsed += STEP;
        if let Some((at, sound)) = self.pending_sound
            && self.elapsed >= at
        {
            self.pending_sound = None;
            self.sound = Some(sound);
        }
        self.timer -= STEP;
        self.resume -= STEP;
        self.touch_delay -= STEP;
        self.paw_delay -= STEP;
        self.travel.cooldown -= STEP;
        if !self.carrying()
            && let Some(ball) = &mut self.ball
            && !self.ball_held
        {
            self.interest -= STEP;
            ball.step(self.world, true);
            self.spin = (self.spin + ball.vx * STEP / 17.).rem_euclid(std::f32::consts::TAU);
            if self.interest <= 0. {
                self.toggle_ball();
            }
        }
        // Start the impulse on the same frame as the projected impact lines.
        if !self.ball_held
            && self.action == Action::Bat
            && self.elapsed >= 0.09
            && self.elapsed - STEP < 0.09
        {
            self.hit_ball();
        }
        if !self.ball_held && self.action == Action::Pounce && self.ball.is_some() {
            // The rig lifts the paws from 0.55 to 1.07 seconds. Cover the
            // fixed horizontal distance in that interval, striking near
            // touchdown only if the real ball is still in reach.
            if self.elapsed > 0.55 {
                let remaining = (1.07 - self.elapsed + STEP).max(STEP);
                self.body.x += (self.goal - self.body.x) * (STEP / remaining);
            }
            if self.elapsed >= 1.02 && self.elapsed - STEP < 1.02 {
                self.hit_ball();
            }
        }
        match self.action {
            Action::Held => return,
            Action::Air => {
                if self.flight_step() {
                    return;
                }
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
        if self.ball_held
            && let Some(ball) = self.ball
        {
            let dx = ball.x - self.body.x;
            if dx.abs() > 8. {
                self.direction = dx.signum();
            }
            let pose = if ball.y > 62. && dx.abs() < 105. {
                Action::Reach
            } else {
                Action::Stalk
            };
            if self.action != pose {
                self.start(pose, 0.);
            }
            return;
        }
        if let Action::Fetch(stage) = self.action {
            self.retrieve_step(stage);
            return;
        }
        // Count quiet routines towards the rest interval, including when
        // running at a reduced frame rate. User input always takes priority.
        let sleepy_after = settings.sleep_minutes as f32 * 60.;
        if self.ball.is_some() {
            self.reset_idle();
            self.energy = (self.energy - STEP / 155.).max(0.);
        } else {
            self.idle += STEP;
            self.energy = (self.energy - STEP * 0.88 / sleepy_after).max(0.);
            if self.mode != Mode::Follow && self.idle >= sleepy_after && self.energy < 0.25 {
                self.start(Action::Sleep, 0.);
                return;
            }
        }
        if self.action == Action::Land && self.timer <= 0. {
            if self.on_ledge() {
                self.start(Action::Drape, 4.8);
            } else if self.greeting && self.mode == Mode::Free {
                self.start(Action::Watch, 1.45);
            } else if std::mem::take(&mut self.startled) && self.ball.is_none() {
                self.routine(routine::STARTLED);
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
        if !matches!(self.action, Action::Sit | Action::Walk | Action::Run) {
            if self.timer > 0. {
                return;
            }
            if let Some(next) = self.routines.next() {
                self.beat(next);
                return;
            }
            self.rest();
        }
        if self.ball.is_some() {
            self.play();
        } else if self.detour > 0. {
            // Finish the short sidestep before returning home or following.
        } else if self.mode == Mode::Stay && self.body.x != self.stay_at {
            let d = (self.body.x - self.stay_at).abs();
            if d < 3. {
                self.body.x = self.stay_at;
                self.rest();
            } else {
                self.walk_to(self.stay_at, d > 260.);
            }
        } else if self.focused {
            if self.action == Action::Sit {
                self.start(
                    if self.on_ledge() {
                        Action::Drape
                    } else {
                        Action::Loaf
                    },
                    12.,
                );
            }
        } else if self.mode == Mode::Follow && self.travel.cross.is_none() {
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
        } else if self.action == Action::Sit
            && let Some(action) = self.pointer.respond(self.trust)
        {
            if self.gaze[0].abs() > 0.07 {
                self.direction = self.gaze[0].signum();
            }
            if self.appearance == Appearance::Westie && action == Action::Reach {
                self.routine(routine::DOG_CURIOUS);
            } else {
                self.start(
                    action,
                    match action {
                        Action::Flinch => 0.77,
                        Action::Reach => 1.4,
                        _ => 1.9,
                    },
                );
            }
        } else if !self.bedtime && self.idle >= sleepy_after - 6.55 && self.action == Action::Sit {
            self.bedtime = true;
            self.routine(routine::BEDTIME);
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
            if delta.abs() > 0.001 {
                self.direction = delta.signum();
            }
            self.body.x += dist * self.direction;
            if delta.abs() <= dist {
                if self.travel.peek {
                    self.direction = if self.body.x < self.world.width * 0.5 {
                        1.
                    } else {
                        -1.
                    };
                    self.start(Action::Peek, 3.35);
                } else if self.travel.cross.is_none() {
                    self.rest();
                }
            }
        }
    }

    pub fn yielding(&self) -> bool {
        self.detour > 0.75
    }

    pub fn set_focused(&mut self, focused: bool) {
        if self.focused == focused {
            return;
        }
        self.focused = focused;
        if focused {
            self.stop_crossing();
            self.greeting = false;
            if self.ball.is_some() && !self.ball_held {
                self.toggle_ball();
            }
            if matches!(
                self.action,
                Action::Sit
                    | Action::Walk
                    | Action::Run
                    | Action::Watch
                    | Action::Chase
                    | Action::Pounce
                    | Action::Dog(_)
            ) {
                self.start(Action::Loaf, 8.);
            }
        } else if self.action == Action::Loaf {
            self.rest();
        }
    }

    pub fn remind(&mut self) {
        if self.mode == Mode::Quiet
            || self.forced_sleep
            || self.ball.is_some()
            || self.travel.cross.is_some()
            || matches!(
                self.action,
                Action::Held
                    | Action::Air
                    | Action::Purr
                    | Action::Meow
                    | Action::Bat
                    | Action::Dog(_)
            )
        {
            return;
        }
        self.wake();
        self.start(Action::Stretch, 1.45);
    }

    fn avoid(&mut self, dt: f32, settings: &Settings, cursor: Option<[f32; 2]>) {
        if !settings.smart_avoid
            || self.mode == Mode::Quiet
            || self.action == Action::Held
            || self.ball.is_some()
            || self.travel.cross.is_some()
        {
            self.detour = 0.;
            return;
        }
        self.detour = (self.detour - dt).max(0.);
        let Some([x, _]) = cursor else {
            return;
        };
        if self.detour > 0.
            || !self.pointer.closing
            || self.pointer.speed < 780.
            || self.pointer.distance > 84.
        {
            return;
        }
        self.detour = 1.68;
        // A sleeping, perched or deliberately interacting cat yields input
        // without waking, losing its support or interrupting the gesture.
        if self.on_ledge()
            || self.greeting
            || !matches!(
                self.action,
                Action::Watch
                    | Action::Sit
                    | Action::Walk
                    | Action::Run
                    | Action::Loaf
                    | Action::Tilt
            )
        {
            return;
        }
        let side = if x < self.body.x { 1. } else { -1. };
        let mut to = self.world.limit(self.body.x + side * 128., PET_MARGIN);
        if (to - self.body.x).abs() < 70. {
            to = self.world.limit(self.body.x - side * 128., PET_MARGIN);
        }
        if (to - x).abs() >= 75. {
            self.walk_to(to, true);
        }
    }

    pub fn tick(&mut self, dt: f32, settings: &Settings, cursor: Option<[f32; 2]>) {
        self.set_appearance(settings.appearance);
        self.set_mode(settings.mode);
        if dt > 1.0 {
            self.accumulator = 0.;
            return;
        }
        let dt = dt.clamp(
            0.,
            if self.action == Action::Sleep {
                0.5
            } else {
                0.25
            },
        );
        self.age = (self.age + dt).rem_euclid(3600.);
        self.pointer.observe(
            dt,
            cursor.filter(|_| self.mode != Mode::Quiet),
            [self.body.x, self.body.y + 48.],
        );
        self.avoid(dt, settings, cursor);
        let swing = match self.action {
            Action::Held => self.pointer.velocity[0] / 1150.,
            Action::Air => self.body.vx / 900.,
            _ => 0.,
        };
        self.sway += (swing.clamp(-1., 1.) - self.sway) * (1. - (-dt * 13.).exp());
        let target = self.ball.map(|b| [b.x, b.y + 17.]).or(cursor);
        let desired = if self.action == Action::Sleep {
            [0., 0.]
        } else if let Some([x, y]) = target {
            let dx = x - self.body.x;
            let dy = self.body.y + 58. - y;
            let near = if self.ball.is_some() {
                1.
            } else {
                (1. - (dx.hypot(dy) - 80.) / 125.).clamp(0., 1.)
            };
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
    fn jumps_between_visible_edges_then_falls_when_the_window_is_lost() {
        let (mut p, s) = startup(Mode::Free);
        run(&mut p, &s, 4.);
        let a = Ledge {
            id: 1,
            origin: 400.,
            left: 465.,
            right: 840.,
            y: 280.,
        };
        let b = Ledge {
            id: 2,
            origin: 0.,
            left: 68.,
            right: 300.,
            y: 146.,
        };
        assert!(p.explore(&[a, b], true));
        run(&mut p, &s, 0.24);
        assert!(p.body.y > 50. && p.body.y < 380.);
        run(&mut p, &s, 1.3);
        assert_eq!(p.action, Action::Drape);
        assert_eq!(p.body.y, a.y);
        let x = p.body.x;
        let moved = Ledge {
            origin: 370.,
            left: 435.,
            right: 810.,
            y: 318.,
            ..a
        };
        p.follow_ledge(&[moved, b]);
        assert_eq!([p.body.x, p.body.y], [x - 30., 318.]);
        p.walk_to(100., false);
        run(&mut p, &s, 2.);
        assert_eq!(p.body.x, moved.left);
        assert!(p.explore(&[moved, b], true));
        run(&mut p, &s, 1.6);
        assert_eq!(p.body.y, b.y);
        assert_eq!(p.body.x, b.right);
        p.follow_ledge(&[moved]);
        assert!(!p.on_ledge());
        assert_eq!(p.action, Action::Air);
        run(&mut p, &s, 1.3);
        assert_eq!(p.body.y, 0.);
    }

    #[test]
    fn interrupted_leap_and_manual_actions_never_leave_a_floating_cat() {
        let (mut p, mut s) = startup(Mode::Free);
        let edge = Ledge {
            id: 3,
            origin: 260.,
            left: 330.,
            right: 860.,
            y: 225.,
        };
        run(&mut p, &s, 4.);
        assert!(p.explore(&[edge], true));
        run(&mut p, &s, 0.32);
        s.select(Mode::Quiet);
        run(&mut p, &s, 2.);
        assert!(!p.on_ledge());
        assert_eq!(p.action, Action::Sleep);
        assert_eq!(p.body.y, 0.);
        s.select(Mode::Free);
        run(&mut p, &s, 1.5);
        assert!(p.explore(&[edge], true));
        run(&mut p, &s, 1.7);
        p.toggle_ball();
        run(&mut p, &s, 2.);
        assert!(!p.on_ledge());
        assert_eq!(p.body.y, 0.);
        assert!(!p.explore(&[edge], true));
    }

    #[test]
    fn edge_peek_and_crossing_can_be_interrupted() {
        let (mut p, s) = startup(Mode::Free);
        run(&mut p, &s, 4.);
        p.peek();
        run(&mut p, &s, 2.6);
        assert_eq!(p.action, Action::Peek);
        assert_eq!(p.direction, -1.);
        p.touch(true);
        assert_eq!(p.action, Action::Purr);
        run(&mut p, &s, 2.2);
        assert!(p.begin_crossing(64.));
        run(&mut p, &s, 0.25);
        p.hold();
        assert!(p.crossing().is_none());
        p.drop_at(130., 0., [0., 0.]);
        run(&mut p, &s, 3.1);
        assert!(p.begin_crossing(64.));
        run(&mut p, &s, 0.8);
        assert!(p.at_exit());
        p.enter_screen(
            World {
                width: 800.,
                height: 420.,
            },
            736.,
        );
        run(&mut p, &s, 1.);
        assert!(!p.at_exit());
        assert!((p.body.x - 618.).abs() < 0.1);
    }

    #[test]
    fn grooming_runs_in_order_and_touch_interrupts_the_chain() {
        let (mut p, s) = startup(Mode::Stay);
        run(&mut p, &s, 1.);
        p.routine(&[(Action::Lick, 0.5), (Action::Wash, 0.8), (Action::Loaf, 7.)]);
        run(&mut p, &s, 0.6);
        assert_eq!(p.action, Action::Wash);
        p.touch(true);
        assert_eq!(p.action, Action::Purr);
        run(&mut p, &s, 2.4);
        assert_eq!(p.action, Action::Sit);
        assert_eq!(p.resting_x(), 500.);
    }

    #[test]
    fn fast_throw_startles_once_and_quiet_preempts_every_routine() {
        let (mut p, mut s) = startup(Mode::Free);
        p.drop_at(480., 8., [920., 0.]);
        run(&mut p, &s, 0.55);
        assert_eq!(p.action, Action::Startle);
        s.select(Mode::Quiet);
        run(&mut p, &s, 4.);
        assert_eq!(p.action, Action::Sleep);
        s.restore();
        run(&mut p, &s, 2.);
        assert_eq!(p.action, Action::Sit);
    }

    #[test]
    fn routines_do_not_delay_auto_sleep_at_reduced_frame_rates() {
        for seed in 0..48 {
            let (mut p, mut s) = startup(Mode::Stay);
            p.rng = SmallRng::seed_from_u64(seed);
            s.sleep_minutes = 1;
            for _ in 0..(62 * 15) {
                p.tick(1. / 15., &s, None);
            }
            assert_eq!(p.action, Action::Sleep, "seed {seed}");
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
    fn avoid_fast_approach_and_return_home_without_waking_sleepers() {
        let (mut p, mut s) = startup(Mode::Stay);
        s.smart_avoid = true;
        run(&mut p, &s, 1.);
        p.tick(1. / 15., &s, Some([475., 48.]));
        assert!(p.yielding());
        assert!(p.body.x > 500.);
        run(&mut p, &s, 1.1);
        assert!(!p.yielding());
        assert!(p.body.x > 610.);
        run(&mut p, &s, 2.8);
        assert_eq!(p.body.x, 500.);
        p.sleep();
        p.tick(0.2, &s, Some([490., 48.]));
        assert!(p.yielding());
        assert_eq!(p.action, Action::Sleep);
        run(&mut p, &s, 3.);
        assert_eq!(p.action, Action::Sleep);
    }

    #[test]
    fn slow_mouse_move_or_disabled_avoidance_keeps_interaction() {
        let (mut p, mut s) = startup(Mode::Stay);
        run(&mut p, &s, 1.);
        p.tick(1. / 15., &s, Some([498., 48.]));
        assert!(!p.yielding());
        s.smart_avoid = true;
        for x in (400..500).step_by(3) {
            p.tick(1. / 30., &s, Some([x as f32, 48.]));
            assert!(!p.yielding());
        }
        p.touch(true);
        assert_eq!(p.action, Action::Purr);
    }

    #[test]
    fn focus_pauses_follow_without_losing_the_mode_and_respects_manual_sleep() {
        let (mut p, s) = startup(Mode::Follow);
        run(&mut p, &s, 1.);
        p.set_focused(true);
        let home = p.body.x;
        for _ in 0..110 {
            p.tick(0.2, &s, Some([1020., 50.]));
        }
        assert_eq!(p.body.x, home);
        assert_eq!(p.action, Action::Loaf);
        p.set_focused(false);
        run(&mut p, &s, 4.);
        assert!((p.body.x - 310.).abs() < 1.);
        p.sleep();
        p.remind();
        assert_eq!(p.action, Action::Sleep);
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
    fn moving_a_held_ball_uses_live_gaze_without_stepping_its_physics() {
        let (mut p, s) = startup(Mode::Stay);
        run(&mut p, &s, 1.);
        p.toggle_ball();
        let before = p.age;
        p.grip_ball(Some([455., 135.]));
        run(&mut p, &s, 1.);
        assert!(p.age > before && p.gaze[0] < -0.45 && p.gaze[1] < -0.9);
        assert_eq!(p.action, Action::Reach);
        assert_eq!(p.ball, Some(Body::new(455., 135.)));
        p.grip_ball(Some([615., 14.]));
        run(&mut p, &s, 1.);
        assert!(p.gaze[0] > 0.9 && p.gaze[1] > 0.3);
        assert_eq!(p.action, Action::Stalk);
        assert_eq!(p.body.x, 500.);
        p.throw_ball(615., 14., [300., 320.]);
        run(&mut p, &s, 0.15);
        assert!(p.ball.unwrap().x > 640.);
        run(&mut p, &s, 3.);
        assert!(p.body.x > 500.);
    }

    #[test]
    fn user_renews_play_but_self_hits_expire_and_stay_returns_home() {
        let (mut p, s) = startup(Mode::Stay);
        run(&mut p, &s, 2.);
        p.toggle_ball();
        run(&mut p, &s, 34.);
        assert!(p.ball.is_some());
        p.throw_ball(900., 0., [0., 0.]);
        run(&mut p, &s, 32.);
        assert!(p.ball.is_some());
        run(&mut p, &s, 54.);
        assert!(p.ball.is_none());
        assert!((p.body.x - 500.).abs() < 1.);
    }

    #[test]
    fn touch_reactions_respect_sleep_and_quiet() {
        let (mut p, mut s) = startup(Mode::Stay);
        run(&mut p, &s, 2.);
        p.touch_at(Zone::Ear, false);
        assert_eq!(p.zone, Zone::Ear);
        assert_eq!(p.action, Action::Meow);
        p.sleep();
        p.touch_at(Zone::Chin, true);
        assert_eq!(p.action, Action::Wake);
        s.select(Mode::Quiet);
        run(&mut p, &s, 2.);
        p.touch_at(Zone::Tail, false);
        p.throw_ball(100., 30., [0., 0.]);
        assert_eq!(p.action, Action::Sleep);
        assert!(p.ball.is_none());
    }

    #[test]
    fn pouncing_aligns_with_touchdown_and_a_moving_ball_can_escape() {
        for moved in [false, true] {
            let (mut p, s) = startup(Mode::Stay);
            run(&mut p, &s, 1.);
            p.toggle_ball();
            p.throw_ball(620., 0., [0.; 2]);
            run(&mut p, &s, 0.5);
            assert_eq!(p.action, Action::Pounce);
            let from = p.body.x;
            run(&mut p, &s, 0.4);
            assert_eq!(p.body.x, from);
            if moved {
                p.throw_ball(875., 0., [0.; 2]);
            }
            run(&mut p, &s, 0.46);
            assert!(p.body.x > from && p.body.x < 586.);
            assert_eq!(p.ball.unwrap().vx, 0.);
            run(&mut p, &s, 0.18);
            assert!((p.body.x - 586.).abs() < 0.01);
            assert_eq!(p.ball.unwrap().vx > 0., !moved);
            p.toggle_ball();
            run(&mut p, &s, 2.);
            assert_eq!(p.body.x, 500.);
        }
    }

    #[test]
    fn interrupting_the_first_look_does_not_block_later_exploration() {
        let (mut p, s) = startup(Mode::Free);
        run(&mut p, &s, 1.);
        assert_eq!(p.action, Action::Watch);
        p.roll();
        run(&mut p, &s, 1.5);
        assert!(!p.greeting);
        p.travel.cooldown = 0.;
        assert!(p.ready_to_explore());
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
