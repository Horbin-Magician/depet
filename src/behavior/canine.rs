//! Dog requests share a clock with the rest of the simulation. An idle
//! trick has the same motion, but only a deliberate interaction makes sound.
use super::{Action, Appearance, Body, Mode, PET_MARGIN, Pet, STEP, Sound, Zone};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retrieve {
    PickUp,
    Carry,
    Give,
}

impl Retrieve {
    pub(crate) const REACH: f32 = 44.;
    pub(crate) const SPEED: f32 = 190.;
    pub(crate) const LIFT: f32 = 0.11;
    pub(crate) const TURN: f32 = 0.42;
    pub(crate) const RELEASE: f32 = 0.60;

    pub(crate) fn pivot(t: f32) -> f32 {
        ((t - Self::LIFT) / (Self::TURN - Self::LIFT)).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trick {
    Bark,
    Listen,
    Paw,
    Bow,
    Sniff,
    Dig,
    Shake,
    Wag,
}

impl Trick {
    // The paws alternate. One full cycle brings the same foot forward.
    pub(crate) const DIG_START: f32 = 0.38;
    pub(crate) const DIG_INTERVAL: f32 = 0.23;

    // Both native menus use the same order and tags 40 through 47.
    pub const ALL: [Self; 8] = [
        Self::Bark,
        Self::Listen,
        Self::Paw,
        Self::Bow,
        Self::Sniff,
        Self::Dig,
        Self::Shake,
        Self::Wag,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Bark => "汪一声",
            Self::Listen => "歪头听",
            Self::Paw => "握个手",
            Self::Bow => "邀请玩耍",
            Self::Sniff => "闻一闻",
            Self::Dig => "刨刨地",
            Self::Shake => "抖抖毛",
            Self::Wag => "摇尾撒娇",
        }
    }

    pub const fn beat(self) -> (Action, f32) {
        let duration = match self {
            Self::Bark => 1.10,
            Self::Listen => 1.72,
            Self::Paw => 1.87,
            Self::Bow => 1.76,
            Self::Sniff => 1.98,
            Self::Dig => 1.93,
            Self::Shake => 1.39,
            Self::Wag => 2.15,
        };
        (Action::Dog(self), duration)
    }

    // The clips keep their natural attacks. Allow for the time it takes
    // to lower the nose or transfer weight before the first paw strike.
    fn sound_delay(self) -> f32 {
        match self {
            Self::Bark | Self::Wag | Self::Listen => 0.,
            Self::Paw => 0.41,
            Self::Bow => 0.29,
            Self::Sniff => 0.26,
            Self::Dig => Self::DIG_START - 0.07,
            Self::Shake => 0.13,
        }
    }
}

impl Pet {
    // A short roll near the paws is a nose-bumping game. Only a human
    // throw can start a retrieve, and only once per throw.
    pub(super) fn fetch_goal(&self, x: f32) -> Option<f32> {
        self.fetch_from.filter(|home| (home - x).abs() >= 145.)
    }

    pub fn carrying(&self) -> bool {
        self.ball.is_some()
            && !self.ball_held
            && matches!(self.action, Action::Fetch(Retrieve::Carry | Retrieve::Give))
    }

    pub(super) fn try_retrieve(&mut self, ball: Body) -> bool {
        let Some(home) = self.fetch_goal(ball.x) else {
            return false;
        };
        if (ball.x - self.body.x).abs() > 60. {
            return false;
        }
        if ball.y > 3. || ball.vy.abs() > 90. || ball.vx.abs() > 34. || self.paw_delay > 0.5 {
            if self.action != Action::Sit {
                self.rest();
            }
            return true;
        }
        let side = (ball.x - home).signum();
        let goal = self
            .world
            .limit(ball.x - side * Retrieve::REACH, PET_MARGIN);
        if (goal - self.body.x).abs() > 3. {
            self.walk_to(goal, false);
            return true;
        }
        self.direction = side;
        self.start(Action::Fetch(Retrieve::PickUp), 0.36);
        true
    }

    pub(super) fn retrieve_step(&mut self, stage: Retrieve) {
        use Retrieve::*;
        let Some(ball) = self.ball else {
            self.rest();
            return;
        };
        match stage {
            PickUp => {
                if self.timer > 0. {
                    return;
                }
                let gap = (ball.x - self.body.x) * self.direction;
                let Some(goal) = self
                    .fetch_goal(ball.x)
                    .filter(|_| (31.0..=53.).contains(&gap) && ball.y <= 5.)
                else {
                    self.rest();
                    return;
                };
                self.fetch_from = None;
                self.goal = goal;
                self.ball = Some(Body::new(
                    self.body.x + self.direction * Retrieve::REACH,
                    0.,
                ));
                self.direction = (self.goal - self.body.x).signum();
                self.start(Action::Fetch(Carry), 0.);
            }
            Carry => {
                // Finish turning before pushing off. The simulation keeps
                // the toy in world space even during a camera orbit.
                let turn = Retrieve::pivot(self.elapsed);
                if self.elapsed >= Retrieve::TURN {
                    let dx = self.goal - self.body.x;
                    let step = Retrieve::SPEED * STEP;
                    self.body.x += dx.clamp(-step, step);
                    if dx.abs() <= step {
                        self.start(Action::Fetch(Give), Retrieve::RELEASE);
                    }
                }
                let x = self.body.x
                    - self.direction * Retrieve::REACH * (turn * std::f32::consts::PI).cos();
                self.ball = Some(Body::new(x, 9. * (turn * 2.).min(1.)));
            }
            Give => {
                let x = self
                    .world
                    .limit(self.body.x + self.direction * Retrieve::REACH, 17.);
                self.ball = Some(Body::new(x, 9. * (self.timer / Retrieve::RELEASE).max(0.)));
                if self.timer <= 0. {
                    self.paw_delay = 4.;
                    self.beat(Trick::Wag.beat());
                }
            }
        }
    }

    pub fn perform(&mut self, trick: Trick) {
        if self.appearance != Appearance::Westie
            || self.mode == Mode::Quiet
            || matches!(self.action, Action::Held | Action::Air)
            || self.ball_held
        {
            return;
        }
        self.forced_sleep = false;
        self.detour = 0.;
        self.reset_idle();
        let (action, duration) = trick.beat();
        self.start(action, duration);
        let delay = trick.sound_delay();
        if delay > 0. {
            self.pending_sound = Some((delay, Sound::Dog(trick)));
        } else {
            self.sound = Some(Sound::Dog(trick));
        }
    }

    pub(super) fn dog_touch(&mut self, zone: Zone, petting: bool) {
        let trick = if petting {
            Trick::Wag
        } else {
            match zone {
                Zone::Head => Trick::Bark,
                Zone::Ear => Trick::Listen,
                Zone::Paw => Trick::Paw,
                Zone::Nose | Zone::Yarn => Trick::Sniff,
                Zone::Back => Trick::Shake,
                Zone::Tail => Trick::Bow,
                Zone::Chin | Zone::Belly => Trick::Wag,
            }
        };
        if petting
            && self.strokes > 1
            && self.action == Action::Dog(Trick::Wag)
            && self.elapsed < 1.7
        {
            // Let the whole exhale finish even if another stroke arrives.
            return;
        }
        self.perform(trick);
        self.zone = zone;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Settings, physics::World};

    fn ready() -> (Pet, Settings) {
        let settings = Settings {
            mode: Mode::Stay,
            appearance: Appearance::Westie,
            audio: true,
            ..Default::default()
        };
        let mut pet = Pet::new(
            World {
                width: 1100.,
                height: 500.,
            },
            510.,
            Mode::Stay,
            42,
        );
        for _ in 0..60 {
            pet.tick(1. / 60., &settings, None);
        }
        assert_eq!(pet.action, Action::Sit);
        (pet, settings)
    }

    #[test]
    fn a_long_throw_is_fetched_once_to_the_throwers_position() {
        for fps in [20, 30, 60] {
            for x in [None, Some(17.), Some(200.), Some(670.), Some(1083.)] {
                let (mut pet, settings) = ready();
                let home = pet.body.x;
                if let Some(x) = x {
                    pet.throw_ball(x, 26., [0., 18.]);
                } else {
                    pet.toggle_ball();
                }
                let mut actions = vec![];
                let mut last = pet.body.x;
                for _ in 0..fps * 12 {
                    pet.tick(1. / fps as f32, &settings, None);
                    if actions.last() != Some(&pet.action) {
                        actions.push(pet.action);
                    }
                    assert!(pet.sound.is_none());
                    if pet.carrying() {
                        assert!((last - pet.body.x).abs() <= Retrieve::SPEED / fps as f32 + 2.);
                        let ball = pet.ball.unwrap();
                        assert!(ball.y >= 0. && ball.x >= 17. && ball.x <= pet.world.width - 17.);
                        assert!((ball.x - pet.body.x).abs() <= Retrieve::REACH + 0.001);
                    }
                    last = pet.body.x;
                    if pet.action == Action::Dog(Trick::Wag) {
                        break;
                    }
                }
                assert!(
                    actions.ends_with(&[
                        Action::Fetch(Retrieve::PickUp),
                        Action::Fetch(Retrieve::Carry),
                        Action::Fetch(Retrieve::Give),
                        Action::Dog(Trick::Wag),
                    ]),
                    "{x:?} @ {fps} fps {actions:?}"
                );
                assert_eq!(pet.body.x, home);
                assert_eq!(pet.ball.unwrap().y, 0.);
                assert_eq!((pet.ball.unwrap().x - home).abs(), Retrieve::REACH);
                assert!(pet.fetch_from.is_none());
            }
        }
    }

    #[test]
    fn short_rolls_get_a_nudge_and_a_new_throw_interrupts_a_retrieve() {
        let (mut pet, settings) = ready();
        pet.throw_ball(pet.body.x + 40., 0., [0., 0.]);
        for _ in 0..34 {
            pet.tick(1. / 60., &settings, None);
        }
        assert_eq!(pet.action, Action::Bat);
        assert!(pet.ball.unwrap().vx > 0.);
        pet.throw_ball(885., 0., [0., 0.]);
        for _ in 0..420 {
            pet.tick(1. / 60., &settings, None);
            if pet.carrying() {
                break;
            }
        }
        assert!(pet.carrying());
        pet.touch_at(Zone::Yarn, false);
        assert!(!pet.carrying());
        assert!(pet.ball.unwrap().vy > 0.);
        pet.toggle_ball();
        assert!(pet.ball.is_none() && pet.fetch_from.is_none());
    }

    #[test]
    fn manual_tricks_play_once_at_the_right_beat_at_both_frame_rates() {
        for fps in [30, 60] {
            let (mut pet, settings) = ready();
            for trick in Trick::ALL {
                let (action, duration) = trick.beat();
                pet.perform(trick);
                assert_eq!(pet.action, action);
                let mut sounds = vec![];
                for _ in 0..((duration + 0.2) * fps as f32) as usize {
                    if let Some(sound) = pet.sound.take() {
                        assert!(
                            (pet.elapsed - trick.sound_delay()).abs() <= 1. / fps as f32 + 0.001
                        );
                        sounds.push(sound);
                    }
                    pet.tick(1. / fps as f32, &settings, None);
                }
                assert_eq!(sounds, [Sound::Dog(trick)]);
                assert_eq!(pet.action, Action::Sit);
                assert_eq!(pet.body.x, 510.);
            }
        }
    }

    #[test]
    fn taps_and_strokes_route_to_dog_actions_and_sleep_still_wins() {
        for (zone, trick) in [
            (Zone::Nose, Trick::Sniff),
            (Zone::Paw, Trick::Paw),
            (Zone::Ear, Trick::Listen),
            (Zone::Back, Trick::Shake),
            (Zone::Tail, Trick::Bow),
            (Zone::Head, Trick::Bark),
            (Zone::Chin, Trick::Wag),
            (Zone::Belly, Trick::Wag),
        ] {
            let (mut pet, settings) = ready();
            pet.touch_at(zone, false);
            assert_eq!((pet.zone, pet.action), (zone, Action::Dog(trick)));
            pet.touch_at(zone, true);
            assert_eq!(pet.action, Action::Dog(Trick::Wag));
            assert_eq!(pet.sound.take(), Some(Sound::Dog(Trick::Wag)));
            pet.tick(0.1, &settings, None);
            pet.touch_at(zone, true);
            assert!(pet.sound.is_none() && pet.elapsed > 0.);
            pet.sleep();
            pet.touch_at(zone, false);
            assert_eq!(pet.action, Action::Wake);
            assert!(pet.sound.is_none());
        }
    }

    #[test]
    fn taps_can_change_trick_in_quick_succession_but_rubbing_across_zones_is_one_gesture() {
        let (mut pet, settings) = ready();
        for (zone, trick) in [
            (Zone::Ear, Trick::Listen),
            (Zone::Nose, Trick::Sniff),
            (Zone::Paw, Trick::Paw),
        ] {
            pet.touch_at(zone, false);
            assert_eq!(pet.action, Action::Dog(trick));
            pet.tick(0.2, &settings, None);
        }
        pet.touch_at(Zone::Paw, false);
        pet.touch_at(Zone::Paw, false);
        assert_eq!(pet.sound.take(), Some(Sound::Dog(Trick::Wag)));
        for zone in [Zone::Head, Zone::Chin, Zone::Back] {
            pet.tick(0.1, &settings, None);
            pet.touch_at(zone, true);
            assert_eq!(pet.action, Action::Dog(Trick::Wag));
            assert!(pet.sound.is_none());
        }
        pet.touch_at(Zone::Tail, false);
        assert_eq!(pet.action, Action::Dog(Trick::Bow));
    }

    #[test]
    fn touching_during_an_idle_wag_plays_one_exhale_and_cancels_the_routine() {
        let (mut pet, settings) = ready();
        pet.routine(crate::routine::DOG_WELCOME);
        pet.tick(0.1, &settings, None);
        assert!(pet.sound.is_none());
        pet.touch(true);
        pet.touch(true);
        assert_eq!(pet.sound.take(), Some(Sound::Dog(Trick::Wag)));
        for _ in 0..140 {
            pet.tick(1. / 60., &settings, None);
            assert!(pet.sound.is_none());
        }
        assert_eq!(pet.action, Action::Sit);
    }

    #[test]
    fn interruption_drops_delayed_foley_and_a_switch_keeps_physics() {
        let (mut pet, mut settings) = ready();
        pet.perform(Trick::Dig);
        pet.tick(0.15, &settings, None);
        pet.perform(Trick::Bark);
        assert_eq!(pet.sound.take(), Some(Sound::Dog(Trick::Bark)));
        pet.tick(0.2, &settings, None);
        assert_eq!(pet.sound, None);
        pet.perform(Trick::Sniff);
        settings.appearance = Appearance::Midnight;
        for _ in 0..30 {
            pet.tick(1. / 60., &settings, None);
        }
        assert_eq!(pet.action, Action::Sit);
        assert_eq!(pet.sound, None);
        pet.perform(Trick::Bow);
        assert_eq!(pet.action, Action::Sit);
        pet.touch(false);
        assert_eq!(pet.sound.take(), Some(Sound::Mew));
        pet.jump();
        let body = pet.body;
        pet.set_appearance(Appearance::Westie);
        pet.perform(Trick::Dig);
        assert_eq!(pet.body, body);
        assert_eq!(pet.action, Action::Air);
        settings.appearance = Appearance::Westie;
        settings.mode = Mode::Quiet;
        for _ in 0..90 {
            pet.tick(1. / 60., &settings, None);
        }
        for trick in Trick::ALL {
            pet.perform(trick);
            assert_eq!(pet.action, Action::Sleep);
            assert!(pet.sound.is_none());
        }
    }

    #[test]
    fn idle_dog_can_dig_and_greet_without_cat_behaviour_or_unsolicited_sound() {
        let (mut pet, settings) = ready();
        pet.trust = 0.9;
        assert!(pet.greet(true));
        assert!(matches!(pet.action, Action::Dog(_)));
        let mut dug = false;
        for _ in 0..7200 {
            pet.tick(1. / 30., &settings, None);
            assert!(!matches!(
                pet.action,
                Action::Purr | Action::Meow | Action::Wash | Action::Lick | Action::Knead
            ));
            assert!(pet.sound.is_none());
            dug |= pet.action == Action::Dog(Trick::Dig);
        }
        assert!(dug);
    }
}
