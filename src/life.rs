//! Local companionship. Aggregate a few counters, never an event journal.
//! Wall time selects the day and hours. Only active elapsed time is credited.
use crate::{
    behavior::{Action, Pet},
    config::{Mode, Settings},
};
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use windows_sys::Win32::{Foundation::SYSTEMTIME, System::SystemInformation::GetLocalTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalTime {
    pub date: u32,
    pub hour: u8,
}

impl LocalTime {
    #[cfg(target_os = "macos")]
    pub fn now() -> Self {
        let now = crate::config::unix_seconds() as libc::time_t;
        let mut local = std::mem::MaybeUninit::uninit();
        // localtime_r writes a caller-owned tm, respecting the system time zone.
        let t = unsafe {
            if libc::localtime_r(&now, local.as_mut_ptr()).is_null() {
                return Self {
                    date: 19700101,
                    hour: 0,
                };
            }
            local.assume_init()
        };
        Self {
            date: ((t.tm_year + 1900) * 10000 + (t.tm_mon + 1) * 100 + t.tm_mday) as u32,
            hour: t.tm_hour as u8,
        }
    }

    #[cfg(windows)]
    pub fn now() -> Self {
        let mut t = SYSTEMTIME::default();
        unsafe {
            GetLocalTime(&mut t);
        }
        Self {
            date: u32::from(t.wYear) * 10000 + u32::from(t.wMonth) * 100 + u32::from(t.wDay),
            hour: t.wHour as u8,
        }
    }

    pub fn night(self, s: &Settings) -> bool {
        let [from, to] = s.night_hours;
        if from < to {
            (from..to).contains(&self.hour)
        } else {
            self.hour >= from || self.hour < to
        }
    }

    fn period(self) -> usize {
        usize::from(self.hour / 6).min(3)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Memory {
    pub met: u32,
    pub last_day: u32,
    pub days: u32,
    pub greeted: u32,
    pub seconds: u64,
    pub bond: u16,
    pub pets: u16,
    pub plays: u16,
    pub periods: [u16; 4],
}

impl Default for Memory {
    fn default() -> Self {
        Self {
            met: 0,
            last_day: 0,
            days: 0,
            greeted: 0,
            seconds: 0,
            bond: 180,
            pets: 0,
            plays: 0,
            periods: [0; 4],
        }
    }
}

impl Memory {
    pub fn favorite_period(self) -> Option<usize> {
        let (i, count) = self.periods.iter().enumerate().max_by_key(|&(_, v)| v)?;
        (*count >= 5 && self.periods.iter().filter(|&n| n == count).count() == 1).then_some(i)
    }

    pub fn likes_play(self) -> bool {
        self.plays >= 3 && self.plays > self.pets
    }

    pub fn record(&mut self, time: LocalTime, play: bool) {
        // Gradually discount much older habits. Bounded totals ensure
        // that a new routine can replace the old one even after years.
        if self.periods.iter().any(|&n| n >= 128) {
            self.periods.iter_mut().for_each(|x| *x /= 2);
        }
        if self.pets.max(self.plays) >= 128 {
            self.pets /= 2;
            self.plays /= 2;
        }
        self.periods[time.period()] += 1;
        if play {
            self.plays += 1;
        } else {
            self.pets += 1;
        }
    }
}

pub struct Life {
    time: LocalTime,
    fractional: f32,
    until_refresh: f32,
    loaded: Option<(bool, u32)>,
}

impl Default for Life {
    fn default() -> Self {
        Self {
            time: LocalTime::now(),
            fractional: 0.,
            until_refresh: 0.,
            loaded: None,
        }
    }
}

impl Life {
    pub fn interaction(&self, s: &mut Settings, play: bool) {
        if s.remember && s.mode != Mode::Quiet {
            s.memory.record(self.time, play);
        }
    }

    pub fn update(&mut self, dt: f32, s: &mut Settings, pet: &mut Pet, visible: bool) {
        self.until_refresh -= dt;
        if self.until_refresh <= 0. {
            self.time = LocalTime::now();
            self.until_refresh = 1.;
        }
        self.track(self.time, dt, s, pet, visible);
    }

    fn track(&mut self, clock: LocalTime, dt: f32, s: &mut Settings, pet: &mut Pet, visible: bool) {
        let m = &mut s.memory;
        if self.loaded != Some((s.remember, m.met)) {
            pet.trust = if s.remember {
                m.bond.min(1000) as f32 / 1000.
            } else {
                0.18
            };
            self.fractional = 0.;
            self.loaded = Some((s.remember, m.met));
        }
        if !s.remember || !visible || s.mode == Mode::Quiet {
            return;
        }
        if (0.0..=1.0).contains(&dt) {
            self.fractional += dt;
            if self.fractional >= 1. {
                let whole = self.fractional.floor();
                self.fractional -= whole;
                m.seconds = m.seconds.saturating_add(whole as u64);
            }
        }
        if m.met == 0 {
            m.met = clock.date;
            self.loaded = Some((true, m.met));
        }
        if m.last_day < clock.date {
            m.last_day = clock.date;
            m.days = m.days.saturating_add(1);
            if m.days > 1 {
                pet.trust = (pet.trust + 0.012).min(1.);
            }
        }
        if s.daily_hello && clock.date > m.greeted && pet.say_hello(m.likes_play()) {
            m.greeted = clock.date;
        }
        m.bond = (pet.trust * 1000.).round() as u16;
    }

    /// Return a runtime copy. Automatic quiet hours never overwrite the
    /// user's configured activity, sleep interval or audio switch.
    pub fn effective(&self, s: Settings) -> Settings {
        self.at(self.time, s)
    }

    fn at(&self, clock: LocalTime, mut s: Settings) -> Settings {
        let night = clock.night(&s);
        if night && s.mute_night {
            s.audio = false;
        }
        if s.rhythm {
            if night {
                s.activity = 1;
                s.sleep_minutes = s.sleep_minutes.min(2);
            } else if (12..14).contains(&clock.hour) {
                s.activity = 1;
            } else if s.remember
                && s.memory.favorite_period() == Some(clock.period())
                && s.activity == 2
            {
                s.activity = 3;
            }
        }
        s
    }
}

impl Pet {
    fn say_hello(&mut self, playful: bool) -> bool {
        if self.action != Action::Sit || self.ball.is_some() || self.on_ledge() || self.yielding() {
            return false;
        }
        self.greet(playful)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::physics::World;

    fn make() -> (Life, Settings, Pet, LocalTime) {
        let s = Settings {
            mode: Mode::Stay,
            ..Default::default()
        };
        let mut p = Pet::new(
            World {
                width: 1200.,
                height: 700.,
            },
            600.,
            s.mode,
            81,
        );
        for _ in 0..60 {
            p.tick(1. / 60., &s, None);
        }
        (
            Life::default(),
            s,
            p,
            LocalTime {
                date: 20261231,
                hour: 20,
            },
        )
    }

    #[test]
    fn daily_hello_is_once_across_restart_rollover_and_clock_reversal() {
        let (mut life, mut s, mut p, now) = make();
        life.track(now, 0.2, &mut s, &mut p, true);
        assert_eq!(p.action, Action::Hello);
        assert_eq!(s.memory.met, now.date);
        assert_eq!(s.memory.days, 1);
        let (mut life, _, mut p, _) = make();
        life.track(now, 0.4, &mut s, &mut p, true);
        assert_eq!(p.action, Action::Sit);
        let tomorrow = LocalTime {
            date: 20270101,
            hour: 8,
        };
        life.track(tomorrow, 0.2, &mut s, &mut p, true);
        assert_eq!(p.action, Action::Hello);
        assert_eq!(s.memory.days, 2);
        assert!(p.trust > 0.18);
        for _ in 0..120 {
            p.tick(1. / 60., &s, None);
        }
        life.track(now, 0.2, &mut s, &mut p, true);
        assert_eq!(p.action, Action::Sit);
        assert_eq!(s.memory.greeted, tomorrow.date);
        assert_eq!(s.memory.days, 2);
    }

    #[test]
    fn only_visible_active_time_counts_and_opt_out_is_respected() {
        let (mut life, mut s, mut p, now) = make();
        life.track(now, 0.5, &mut s, &mut p, false);
        s.select(Mode::Quiet);
        life.track(now, 0.5, &mut s, &mut p, true);
        assert_eq!(s.memory, Memory::default());
        s.restore();
        life.track(now, 3600., &mut s, &mut p, true);
        for _ in 0..12 {
            life.track(now, 0.25, &mut s, &mut p, true);
        }
        assert_eq!(s.memory.seconds, 3);
        s.remember = false;
        s.memory = Memory::default();
        life.track(now, 1., &mut s, &mut p, true);
        life.interaction(&mut s, false);
        assert_eq!(s.memory, Memory::default());
        assert_eq!(p.trust, 0.18);
    }

    #[test]
    fn bond_persists_and_unlocks_an_affectionate_greeting() {
        let (mut life, mut s, mut p, now) = make();
        s.memory.bond = 810;
        life.track(now, 0.25, &mut s, &mut p, true);
        assert!((p.trust - 0.81).abs() < 0.001);
        for _ in 0..105 {
            p.tick(1. / 60., &s, None);
        }
        assert_eq!(p.action, Action::Knead);
        p.touch_at(crate::interaction::Zone::Back, true);
        life.track(now, 0.2, &mut s, &mut p, true);
        assert!(s.memory.bond > 810);
    }

    #[test]
    fn learned_preference_can_change_and_counts_are_bounded() {
        let (life, mut s, _, evening) = make();
        for _ in 0..240 {
            s.memory.record(evening, true);
        }
        assert_eq!(s.memory.favorite_period(), Some(3));
        assert!(s.memory.likes_play());
        s.rhythm = true;
        assert_eq!(life.at(evening, s).activity, 3);
        let early = LocalTime { hour: 9, ..evening };
        for _ in 0..140 {
            s.memory.record(early, false);
        }
        assert_eq!(s.memory.favorite_period(), Some(1));
        assert!(!s.memory.likes_play());
        assert!(s.memory.periods.iter().all(|&n| n <= 128));
        s.remember = false;
        assert_eq!(life.at(early, s).activity, 2);
    }

    #[test]
    fn quiet_hours_can_cross_midnight_without_overwriting_day_settings() {
        let (life, mut s, _, now) = make();
        s.rhythm = true;
        s.audio = true;
        s.mute_night = true;
        for hour in 0..24 {
            let actual = life.at(LocalTime { hour, ..now }, s);
            assert_eq!(actual.audio, (7..23).contains(&hour));
            if hour == 12 || hour == 23 {
                assert_eq!(actual.activity, 1);
            }
        }
        assert!(s.audio);
        assert_eq!(s.activity, 2);
        s.night_hours = [9, 17];
        assert!(!now.night(&s));
        assert!(LocalTime { hour: 9, ..now }.night(&s));
        assert!(!LocalTime { hour: 17, ..now }.night(&s));
    }
}
