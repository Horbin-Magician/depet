//! Session-only timers use monotonic time. Cooldowns, running countdowns
//! and queued notices never become part of settings.json.
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Durations {
    pub focus: u16,
    pub rest: u16,
    pub countdown: u16,
    /// Minutes for water, movement and eyes. Zero is off.
    pub intervals: [u16; 3],
}

impl Default for Durations {
    fn default() -> Self {
        Self {
            focus: 25,
            rest: 5,
            countdown: 10,
            intervals: [0; 3],
        }
    }
}

impl Durations {
    pub fn validate(&mut self) {
        self.focus = self.focus.clamp(1, 120);
        self.rest = self.rest.clamp(1, 60);
        self.countdown = self.countdown.clamp(1, 240);
        self.intervals = self.intervals.map(|n| n.min(240));
    }
    pub fn minutes(self, kind: Kind) -> u16 {
        match kind {
            Kind::Focus => self.focus,
            Kind::Break => self.rest,
            Kind::Countdown => self.countdown,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Focus,
    Break,
    Countdown,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Focus => "专注",
            Self::Break => "休息",
            Self::Countdown => "倒计时",
        }
    }
    pub fn next(self) -> Option<Self> {
        match self {
            Self::Focus => Some(Self::Break),
            Self::Break => Some(Self::Focus),
            Self::Countdown => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Start(Kind),
    PauseResume,
    Stop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    Done(Kind),
    Water,
    Move,
    Eyes,
    WaterEyes,
    MoveEyes,
    WaterMove,
    Rest,
}
impl Cue {
    pub const ALL: [Self; 10] = [
        Self::Done(Kind::Focus),
        Self::Done(Kind::Break),
        Self::Done(Kind::Countdown),
        Self::Water,
        Self::Move,
        Self::Eyes,
        Self::WaterEyes,
        Self::MoveEyes,
        Self::WaterMove,
        Self::Rest,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Done(Kind::Focus) => "专注完成，歇一歇",
            Self::Done(Kind::Break) => "休息结束啦",
            Self::Done(Kind::Countdown) => "时间到了",
            Self::Water => "喝口水吧",
            Self::Move => "起来走走吧",
            Self::Eyes => "看看远处吧",
            Self::WaterEyes => "喝水，看看远处",
            Self::MoveEyes => "走走，看看远处",
            Self::WaterMove => "走走，喝口水",
            Self::Rest => "走走，喝水，望远",
        }
    }
}

pub const NOTICE_SECONDS: f32 = 6.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Notice {
    pub cue: Cue,
    pub age: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Running {
    pub kind: Kind,
    pub seconds: u64,
    pub total: u64,
    pub paused: bool,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Status {
    pub running: Option<Running>,
    pub completed: Option<Kind>,
    pub last_cue: Option<Cue>,
}

#[derive(Clone, Copy, Debug)]
struct Clock {
    kind: Kind,
    deadline: Instant,
    total: Duration,
    paused: Option<Duration>,
}

impl Clock {
    fn remaining(self, now: Instant) -> Duration {
        self.paused
            .unwrap_or_else(|| self.deadline.saturating_duration_since(now))
    }
}

#[derive(Default)]
pub struct Planner {
    clock: Option<Clock>,
    completed: Option<Kind>,
    pending: Option<(Kind, Instant)>,
    notice: Option<(Cue, Instant)>,
    last_cue: Option<Cue>,
    last: Option<Instant>,
    intervals: [u16; 3],
    elapsed: [Duration; 3],
}

impl Planner {
    pub fn status(&self, now: Instant) -> Status {
        let running = self.clock.map(|c| {
            let remaining = c.remaining(now);
            Running {
                kind: c.kind,
                total: c.total.as_secs(),
                seconds: remaining.as_secs() + u64::from(remaining.subsec_nanos() != 0),
                paused: c.paused.is_some(),
            }
        });
        Status {
            running,
            completed: self.completed,
            last_cue: self.last_cue,
        }
    }

    pub fn command(&mut self, command: Command, now: Instant, durations: Durations) {
        match command {
            Command::Start(kind) => {
                let total = Duration::from_secs(u64::from(durations.minutes(kind)) * 60);
                self.clock = Some(Clock {
                    kind,
                    deadline: now + total,
                    total,
                    paused: None,
                });
                self.completed = None;
                self.pending = None;
                self.notice = None;
                self.last_cue = None;
            }
            Command::PauseResume => {
                if let Some(clock) = &mut self.clock {
                    if let Some(left) = clock.paused.take() {
                        clock.deadline = now + left;
                    } else {
                        clock.paused = Some(clock.remaining(now));
                    }
                }
            }
            Command::Stop => {
                self.clock = None;
                self.completed = None;
                self.pending = None;
                self.notice = None;
                self.last_cue = None;
            }
        }
    }

    pub fn focused(&self) -> bool {
        self.clock
            .is_some_and(|c| c.kind == Kind::Focus && c.paused.is_none())
    }

    /// Explicit countdowns run through full-screen sessions. Defer the
    /// bubble briefly, never wake the desktop or emit a backlog on return.
    pub fn advance(
        &mut self,
        now: Instant,
        settings: Durations,
        available: bool,
    ) -> Option<Notice> {
        let dt = self
            .last
            .replace(now)
            .map_or(Duration::ZERO, |t| now.saturating_duration_since(t));
        if let Some(clock) = self.clock
            && clock.paused.is_none()
            && now >= clock.deadline
        {
            self.completed = Some(clock.kind);
            self.pending = Some((clock.kind, clock.deadline));
            self.clock = None;
        }
        if !available {
            self.notice = None;
        }
        let mut due = 0;
        for (i, minutes) in settings.intervals.into_iter().enumerate() {
            if minutes != self.intervals[i] {
                self.intervals[i] = minutes;
                self.elapsed[i] = Duration::ZERO;
                continue;
            }
            if minutes == 0 || !available || self.focused() || dt > Duration::from_secs(2) {
                continue;
            }
            self.elapsed[i] += dt;
            if self.elapsed[i] >= Duration::from_secs(u64::from(minutes) * 60) {
                self.elapsed[i] = Duration::ZERO;
                due |= 1 << i;
            }
        }
        if let Some((_, began)) = self.notice
            && now.saturating_duration_since(began).as_secs_f32() >= NOTICE_SECONDS
        {
            self.notice = None;
        }
        if available && let Some((kind, when)) = self.pending.take() {
            self.last_cue = Some(Cue::Done(kind));
            if now.saturating_duration_since(when) < Duration::from_secs(120) {
                self.notice = Some((Cue::Done(kind), now));
            }
        } else if due != 0 && self.notice.is_none() {
            let cue = match due {
                1 => Cue::Water,
                2 => Cue::Move,
                4 => Cue::Eyes,
                3 => Cue::WaterMove,
                5 => Cue::WaterEyes,
                6 => Cue::MoveEyes,
                _ => Cue::Rest,
            };
            self.last_cue = Some(cue);
            self.notice = Some((cue, now));
        }
        self.notice.map(|(cue, began)| Notice {
            cue,
            age: now.saturating_duration_since(began).as_secs_f32(),
        })
    }

    /// A click on the cat while a Pomodoro bubble is visible accepts
    /// the next session. Marks on the transparent layer stay click-through.
    pub fn accept(&mut self, now: Instant, durations: Durations) -> bool {
        if let Some((Cue::Done(kind), began)) = self.notice
            && let Some(next) = kind.next()
            && now.saturating_duration_since(began).as_secs_f32() < NOTICE_SECONDS
        {
            self.command(Command::Start(next), now, durations);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Command::*;
    use Kind::*;
    fn clock() -> impl Fn(u64) -> Instant {
        let t = Instant::now();
        move |seconds| t + Duration::from_secs(seconds)
    }
    #[test]
    fn pause_preserves_subseconds_and_does_not_rewrite_the_running_duration() {
        let time = clock();
        let mut p = Planner::default();
        let mut s = Durations::default();
        p.command(Start(Countdown), time(0), s);
        p.command(PauseResume, time(7) + Duration::from_millis(550), s);
        s.countdown = 1;
        assert!(p.advance(time(900), s, true).is_none());
        assert_eq!(p.status(time(900)).running.unwrap().seconds, 593);
        p.command(PauseResume, time(900), s);
        assert!(p.advance(time(1492), s, true).is_none());
        assert_eq!(
            p.advance(time(1492) + Duration::from_millis(450), s, true)
                .unwrap()
                .cue,
            Cue::Done(Countdown)
        );
        assert!(!p.accept(time(1493), s));
        assert!(p.advance(time(1500), s, true).is_none());
        assert_eq!(p.status(time(1500)).completed, Some(Countdown));
        p.command(Stop, time(1500), s);
        assert_eq!(p.status(time(1501)), Status::default());
    }

    #[test]
    fn focus_and_break_require_an_explicit_click_for_the_next_round() {
        let time = clock();
        let mut p = Planner::default();
        let s = Durations::default();
        p.command(Start(Focus), time(0), s);
        assert!(p.focused());
        assert_eq!(
            p.advance(time(1500), s, true).unwrap().cue,
            Cue::Done(Focus)
        );
        assert!(!p.focused());
        assert!(p.accept(time(1503), s));
        assert_eq!(p.status(time(1503)).running.unwrap().kind, Break);
        assert!(!p.accept(time(1504), s));
        assert_eq!(
            p.advance(time(1803), s, true).unwrap().cue,
            Cue::Done(Break)
        );
        assert!(p.accept(time(1805), s));
        assert!(p.focused());
        p.command(PauseResume, time(1806), s);
        assert!(!p.focused());
        p.command(Stop, time(1807), s);
        assert!(p.advance(time(5000), s, true).is_none());
    }

    #[test]
    fn do_not_interrupt_quiet_or_replay_stale_notices() {
        let time = clock();
        let mut p = Planner::default();
        let s = Durations::default();
        p.command(Start(Focus), time(0), s);
        assert!(p.advance(time(1500), s, false).is_none());
        assert!(p.advance(time(1520), s, true).is_some());
        assert!(!p.accept(time(1527), s));
        p.command(Start(Countdown), time(1530), s);
        assert!(p.advance(time(2131), s, false).is_none());
        assert!(p.advance(time(3310), s, true).is_none());
        assert_eq!(p.status(time(3310)).completed, Some(Countdown));
    }

    #[test]
    fn coalesce_only_requested_breaks_and_suspend_while_focused() {
        let time = clock();
        let mut p = Planner::default();
        let mut s = Durations::default();
        for i in 0..=3600 {
            assert!(p.advance(time(i), s, true).is_none());
        }
        s.intervals = [1, 0, 1];
        p.command(Start(Focus), time(3600), s);
        for i in 3601..=3680 {
            assert!(p.advance(time(i), s, true).is_none());
        }
        p.command(Stop, time(3680), s);
        for i in 3681..=3750 {
            assert!(p.advance(time(i), s, false).is_none());
        }
        for i in 3751..3810 {
            assert!(p.advance(time(i), s, true).is_none());
        }
        assert_eq!(p.advance(time(3810), s, true).unwrap().cue, Cue::WaterEyes);
        s.intervals = [0, 1, 0];
        p.advance(time(3811), s, true);
        for i in 3812..3871 {
            p.advance(time(i), s, true);
        }
        assert_eq!(p.advance(time(3871), s, true).unwrap().cue, Cue::Move);
    }
}
