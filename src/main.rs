//! DePet — an offline, non-activating desktop companion.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]
mod audio;
#[cfg_attr(target_os = "macos", path = "macos/desktop.rs")]
mod desktop;
mod drag;
#[cfg_attr(target_os = "macos", path = "macos/effects.rs")]
mod effects;
mod explorer;
mod graphics;
mod input;
mod ledges;
#[cfg(windows)]
mod mask;
#[cfg_attr(target_os = "macos", path = "macos/native.rs")]
mod native;
mod orbit;
mod overlay;
mod persist;
mod preferences;
mod screen;
#[cfg_attr(target_os = "macos", path = "macos/session.rs")]
mod session;
#[cfg(windows)]
mod shadow;
#[cfg_attr(target_os = "macos", path = "macos/startup.rs")]
mod startup;
#[cfg(windows)]
mod tray;
mod visibility;

use depet::{
    behavior::{Action, Pet},
    config::{self, Power, Settings, Store},
};
use depet::{model::SIDE, rig};
use desktop::Desktop;
use gpui::{prelude::*, *};
use graphics::{Graphics, Sprite};
use native::{Event, Role};
use overlay::Overlay;
use preferences::Preferences;
use screen::{Screen, cursor};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

struct Launch {
    graphics: Graphics,
    preferences: bool,
    dir: PathBuf,
}

struct Companion {
    voice: audio::Voice,
    preferences: Option<WindowHandle<Preferences>>,
    opening_prefs: bool,
    overlay: Option<Entity<Overlay>>,
    opening_overlay: bool,
    session: session::Session,
    rig: rig::Rig,
    state: Pet,
    last: Instant,
    desktop: Desktop,
    screen: Screen,
    explorer: explorer::Explorer,
    life: depet::life::Life,
    store: Option<persist::Writer>,
    check_screen: Instant,
    next_save: Instant,
    next_tick: Instant,
    frame_pending: bool,
    vsync: bool,
    battery: bool,
    next_power_check: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Cadence {
    Motion,
    Walk,
    Idle,
    Rest,
}

impl Cadence {
    fn period(self, eco: bool, software: bool) -> Duration {
        Duration::from_micros(match (self, eco) {
            (Self::Motion, false) => 16_667,
            (Self::Walk, false) | (Self::Motion, true) => 33_333,
            (Self::Walk, true) => 50_000,
            (Self::Idle, false) => 66_667,
            // WARP spends CPU time on every segment. Keep idle breathing
            // inexpensive while a button or tray event still wakes instantly.
            (Self::Idle, true) if software => 200_000,
            (Self::Idle, true) => 100_000,
            (Self::Rest, false) => 200_000,
            (Self::Rest, true) => 333_333,
        })
    }
}

fn next_deadline(now: Instant, scheduled: Instant, period: Duration) -> Instant {
    // Small timer overshoots should not accumulate into a slower animation.
    // A stalled driver or a resume starts a fresh period without catch-up.
    if now.saturating_duration_since(scheduled) < period / 2 {
        scheduled + period
    } else {
        now + period
    }
}

fn eco_mode(power: Power, battery: bool, software: bool) -> bool {
    power == Power::Eco || (power == Power::Auto && (battery || software))
}

#[cfg(target_os = "macos")]
fn on_battery() -> bool {
    unsafe extern "C" {
        fn depet_conserve_power() -> bool;
    }
    unsafe { depet_conserve_power() }
}

#[cfg(windows)]
fn on_battery() -> bool {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut state = SYSTEM_POWER_STATUS::default();
    (unsafe { GetSystemPowerStatus(&mut state) } != 0)
        && (state.ACLineStatus == 0 || state.SystemStatusFlag == 1)
}

impl Companion {
    fn new(
        window: &Window,
        launch: Launch,
        session: session::Session,
        cx: &mut Context<Self>,
    ) -> Self {
        #[cfg(target_os = "macos")]
        cx.on_app_quit(|view, _| {
            view.flush();
            async {}
        })
        .detach();
        let (store, mut settings) = Store::load(&launch.dir);
        let store = persist::Writer::new(store);
        settings.expire_quiet(config::unix_seconds());
        let screen = Screen::for_pet(settings.location.unwrap_or([0, 0]), settings)
            .expect("primary work area");
        let world = screen.world();
        let x = screen.start_x(settings.location);
        let mut state = Pet::new(world, x, settings.mode, rand::random());
        state.set_appearance(settings.appearance);
        if settings.location.is_some() {
            state.drop_at(x, 0., [0.; 2]);
        }
        let desktop = Desktop::new(
            window,
            Role::Pet,
            screen.place(state.body),
            settings,
            launch.graphics,
        );
        let (tx, rx) = async_channel::bounded(1);
        if store.recovered {
            desktop
                .native
                .issue
                .set(Some("已从本机备份恢复偏好，陪伴记录未备份"));
        }
        let _ = desktop.native.wake.set(tx);
        if launch.preferences {
            desktop.native.emit(Event::Preferences);
        }
        cx.spawn_in(window, async move |this, cx| {
            let mut delay = Duration::from_millis(16);
            loop {
                let timer = cx.background_executor().timer(delay);
                let Some(input) =
                    futures_lite::future::or(async { rx.recv().await.ok().map(|_| true) }, async {
                        timer.await;
                        Some(false)
                    })
                    .await
                else {
                    break;
                };
                let Ok(Ok(next)) = cx.update(|window, cx| {
                    this.update(cx, |view, cx| {
                        if input {
                            view.next_tick = Instant::now();
                            view.vsync = false;
                        }
                        view.advance(window, cx, false)
                    })
                }) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        let now = Instant::now();
        Self {
            session,
            voice: audio::Voice::default(),
            preferences: None,
            opening_prefs: false,
            overlay: None,
            opening_overlay: false,
            rig: rig::Rig::default().with_appearance(settings.appearance),
            state,
            last: now,
            desktop,
            screen,
            explorer: explorer::Explorer::default(),
            life: depet::life::Life::default(),
            store: Some(store),
            check_screen: now,
            next_save: now + Duration::from_secs(1),
            next_tick: now,
            frame_pending: false,
            vsync: false,
            battery: false,
            next_power_check: now,
        }
    }

    // Align movement with the compositor rather than racing it with an
    // independent 15 ms timer. An occasional fallback tick also lets hidden
    // windows process commands if the platform stops providing frames.
    fn advance(&mut self, window: &mut Window, cx: &mut Context<Self>, frame: bool) -> Duration {
        let now = Instant::now();
        let fallback = Duration::from_millis(90);
        if frame {
            self.frame_pending = false;
        } else if self.vsync && self.frame_pending && now.duration_since(self.last) < fallback {
            return fallback;
        }
        if now + Duration::from_millis(3) >= self.next_tick {
            let rate = self.tick(cx);
            self.vsync = matches!(rate, Cadence::Motion | Cadence::Walk);
            let power = self.desktop.native.settings.get().power;
            if power == Power::Auto && now >= self.next_power_check {
                self.battery = on_battery();
                self.next_power_check = now + Duration::from_secs(5);
            }
            let software = self.desktop.graphics.is_software();
            let period = rate.period(eco_mode(power, self.battery, software), software);
            self.next_tick = next_deadline(now, self.next_tick, period);
        }
        if self.vsync {
            if !self.frame_pending {
                self.frame_pending = true;
                cx.on_next_frame(window, |view, window, cx| {
                    view.advance(window, cx, true);
                });
            }
            fallback
        } else {
            self.next_tick
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(1))
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> Cadence {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let native = &self.desktop.native;
        if self.session.requested() {
            native.summon();
        }
        if self.session.settings_requested() {
            native.emit(Event::Preferences);
        }
        let events = std::mem::take(&mut *native.events.borrow_mut());
        let turning = native.orbit.borrow_mut().advance(dt);
        if let Some(h) = self.preferences
            && h.update(cx, |view, _, cx| view.refresh(cx)).is_err()
        {
            self.preferences = None;
        }
        let mut settings = native.settings.get();
        if settings.quiet_until != 0 && settings.expire_quiet(config::unix_seconds()) {
            native.configure(settings);
        }
        native.check_fullscreen(now, self.screen);
        let cursor = if native.visible() { cursor() } else { None };
        if now >= self.check_screen && !native.pressed() {
            let anchor = self.screen.location(self.state.body.x);
            if let Some(screen) = Screen::for_pet(anchor, settings)
                && screen != self.screen
            {
                self.state.resize(screen.world(), screen.local(anchor)[0]);
                self.screen = screen;
            }
            self.check_screen = now + Duration::from_millis(500);
        }
        self.state.set_appearance(settings.appearance);
        self.state.set_mode(settings.mode);
        let available = native.visible()
            && settings.mode != config::Mode::Quiet
            && !native.dragging()
            && self.state.action != Action::Peek;
        let mut notice = native
            .planner
            .borrow_mut()
            .advance(now, settings.timers, available);
        self.state.set_focused(native.planner.borrow().focused());
        if notice.is_some_and(|n| n.age == 0.) {
            self.state.remind();
        }
        self.life.update(
            dt,
            &mut settings,
            &mut self.state,
            native.visible() && !native.pressed(),
        );
        let mut dropped = false;
        // A tap that just woke a sleeping pet should start at the first
        // pose. Time spent asleep still counts for timers and companionship.
        let anim_dt = if !events.is_empty() {
            dt.min(1. / 60.)
        } else {
            dt
        };
        for event in events {
            // A click to accept a visible Pomodoro prompt is a timer
            // command, not a petting gesture. It must not inflate memory.
            let accepted = matches!(event, Event::Tap(_))
                && self.rig.notice.is_some()
                && self
                    .desktop
                    .native
                    .planner
                    .borrow_mut()
                    .accept(now, settings.timers);
            if accepted {
                notice = None;
                self.state
                    .set_focused(self.desktop.native.planner.borrow().focused());
                continue;
            }
            match event {
                Event::Tap(_) | Event::Stroke(_) | Event::Trick(_)
                    if !matches!(self.state.action, Action::Held | Action::Air) =>
                {
                    self.life.interaction(&mut settings, false)
                }
                Event::Yarn if self.state.ball.is_none() => {
                    self.life.interaction(&mut settings, true)
                }
                _ => {}
            }
            match event {
                #[cfg(target_os = "macos")]
                Event::Exit => {
                    cx.quit();
                    return Cadence::Rest;
                }
                Event::Preferences => self.show_preferences(cx),
                Event::Explore => self.explorer.requested = true,
                Event::Yarn => self.state.toggle_ball(),
                Event::Tap(zone) => self.state.touch_at(zone, false),
                Event::Stroke(zone) => self.state.touch_at(zone, true),
                Event::Trick(trick) => self.state.perform(trick),
                Event::Roll => self.state.roll(),
                Event::Sleep => {
                    if self.state.action == Action::Sleep {
                        self.state.wake();
                    } else {
                        self.state.sleep();
                    }
                }
                Event::Jump => self.state.jump(),
                Event::Restore => self.state.wake(),
                Event::Recall => {
                    if let Some(screen) = Screen::for_pet(cursor.unwrap_or([0, 0]), settings) {
                        self.screen = screen;
                        let world = screen.world();
                        let center = world.width * 0.5;
                        self.state.resize(world, center);
                        self.state.recall(center);
                    }
                }
                Event::Release {
                    cursor,
                    placement,
                    velocity,
                } => {
                    if let Some(screen) = Screen::for_pet(cursor, settings) {
                        self.screen = screen;
                        let [x, y] = screen.local(screen.anchor(placement));
                        self.state.resize(screen.world(), x);
                        self.state.drop_at(x, y, velocity.map(|v| v / screen.scale));
                        dropped = true;
                    }
                }
            }
        }
        let native = &self.desktop.native;
        if settings.remember {
            settings.memory.bond = (self.state.trust * 1000.).round() as u16;
        }
        native.settings.set(settings);
        if native.dragging() {
            self.state.hold();
        } else if self.state.action == Action::Held
            && let Some(pos) = native.position()
        {
            let [x, y] = self.screen.local(self.screen.anchor(pos));
            self.state.drop_at(x, y, [0.; 2]);
        }
        if !native.visible() {
            self.voice.stop();
            self.state.clear_sounds();
            if let Some(layer) = &self.overlay {
                layer.read(cx).hide();
            }
            self.save_if_due(now);
            if turning && self.preferences.is_some() {
                return Cadence::Idle;
            }
            return Cadence::Rest;
        }
        let local = cursor
            .filter(|&p| self.screen.contains(p))
            .map(|p| self.screen.local(p));
        if self.state.ball.is_some()
            && let Some(layer) = &self.overlay
        {
            layer.read(cx).input(&mut self.state, self.screen);
        }
        let effective = self.life.effective(settings);
        if !native.pressed() || native.dragging() {
            self.state
                .tick(if dropped { 0. } else { anim_dt }, &effective, local);
        }
        native.yield_input(self.state.yielding() && !native.pressed());
        let transit = if !native.pressed() {
            self.explorer
                .update(&mut self.state, &mut self.screen, &settings, cursor, dt)
        } else {
            None
        };
        const NO_WINDOW: &str = "附近没有足够宽且上方留空的窗口";
        if self.explorer.unavailable {
            native.issue.set(Some(NO_WINDOW));
        } else if self.state.on_ledge() && native.issue.get() == Some(NO_WINDOW) {
            native.issue.set(None);
        }
        if !effective.audio || effective.volume == 0 {
            self.state.clear_sounds();
        }
        if !self
            .voice
            .update(self.state.sound.take(), self.state.action, effective)
        {
            native.issue.set(Some("音效播放失败，请检查音频设备"));
        }
        self.rig.update(&self.state, anim_dt.min(0.16));
        self.rig.notice =
            notice.filter(|_| !matches!(self.state.action, Action::Held | Action::Peek));
        if settings.mode == config::Mode::Quiet {
            self.rig.silence_effects();
        }
        native.update_menu(
            self.state.action == Action::Sleep,
            self.state.ball.is_some(),
        );
        self.sync_overlay(settings, cx);
        let native = &self.desktop.native;
        let mut moving_window = false;
        let placement = transit.unwrap_or_else(|| self.screen.place(self.state.body));
        if !native.pressed() {
            moving_window = native.schedule(placement);
            settings.location = Some(self.screen.location(self.state.resting_x()));
            native.settings.set(settings);
        }
        self.save_if_due(now);
        // WM_MOVE or WM_SIZE invalidates the GPUI window after placement.
        // Painting here too would draw the same pose once at the old position
        // and again at the new one, doubling the work at lower frame rates.
        if !moving_window {
            cx.notify();
        }
        // Finish short pose blends at full rate even when the next action
        // would otherwise select an idle cadence.
        if turning || self.state.ball.is_some() || self.state.elapsed < 0.2 {
            return Cadence::Motion;
        }
        match self.state.action {
            Action::Sleep if self.state.elapsed > 1. => Cadence::Rest,
            Action::Sit | Action::Watch | Action::Loaf | Action::Drape => Cadence::Idle,
            Action::Walk
            | Action::Lick
            | Action::Wash
            | Action::Yawn
            | Action::Doze
            | Action::Tilt
            | Action::Belly => Cadence::Walk,
            _ => Cadence::Motion,
        }
    }

    fn show_preferences(&mut self, cx: &mut Context<Self>) {
        if let Some(h) = self.preferences {
            let _ = h.update(cx, |_, w, _| desktop::show_preferences(w));
        } else if !self.opening_prefs {
            self.opening_prefs = true;
            let owner = self.desktop.native.clone();
            let graphics = self.desktop.graphics.clone();
            let available = cx.primary_display().map(|d| d.visible_bounds().size);
            let width = available.map_or(496., |a| (a.width.as_f32() - 16.).clamp(410., 496.));
            let height = available.map_or(620., |a| (a.height.as_f32() - 48.).clamp(320., 620.));
            let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("DePet · 偏好设置".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                app_owns_titlebar_drag: true,
                is_resizable: false,
                ..Default::default()
            };
            let task = cx.open_window(options, move |w, cx| {
                #[cfg(target_os = "macos")]
                w.set_native_titlebar_visibility(false);
                desktop::show_preferences(w);
                cx.new(|cx| Preferences::new(owner, graphics, w, cx))
            });
            cx.spawn(async move |this, cx| {
                let handle = task.await.ok();
                let _ = this.update(cx, |view, _| {
                    view.preferences = handle;
                    view.opening_prefs = false;
                });
            })
            .detach();
        }
    }

    fn sync_overlay(&mut self, settings: Settings, cx: &mut Context<Self>) {
        if let Some(layer) = &self.overlay {
            layer.update(cx, |overlay, cx| {
                overlay.sync(
                    &self.state,
                    self.screen,
                    settings,
                    self.desktop.native.pass(),
                    cx,
                )
            });
        } else if !self.opening_overlay && self.state.ball.is_some() {
            self.opening_overlay = true;
            let at = self.screen.place(self.state.body);
            let options = popup_options(cx);
            let graphics = self.desktop.graphics.clone();
            let task = cx.open_window(options, move |window, cx| {
                cx.new(|_| Overlay::new(window, at, graphics))
            });
            cx.spawn(async move |this, cx| {
                let entity = task.await.ok().and_then(|h| h.entity(cx).ok());
                let _ = this.update(cx, |view, _| {
                    view.opening_overlay = false;
                    view.overlay = entity;
                    if view.overlay.is_none() {
                        view.state.ball = None;
                    }
                });
            })
            .detach();
        }
    }

    fn flush(&mut self) {
        if let Some(store) = self.store.take() {
            store.finish(self.desktop.native.settings.get());
        }
    }

    fn save_if_due(&mut self, now: Instant) {
        if now < self.next_save {
            return;
        }
        self.next_save = now + Duration::from_millis(750);
        let moving = matches!(
            self.state.action,
            Action::Held | Action::Air | Action::Walk | Action::Run
        );
        let native = &self.desktop.native;
        const ERROR: &str = "配置只读或无法写入，更改仅本次有效";
        const BACKUP_ERROR: &str = "偏好已保存，无法更新本机备份";
        if let Some(store) = &mut self.store {
            if !store.submit(native.settings.get(), moving) {
                native.issue.set(Some(ERROR));
            } else if store.backup_error() {
                native.issue.set(Some(BACKUP_ERROR));
            } else if matches!(native.issue.get(), Some(ERROR | BACKUP_ERROR)) {
                native.issue.set(None);
            }
        }
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let angle = self.desktop.native.orbit.borrow().angle();
        self.desktop
            .render(Sprite::Kitten(&self.rig, angle), window)
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let dir = args
        .windows(2)
        .find(|v| v[0] == "--data-dir")
        .map(|v| PathBuf::from(&v[1]));
    let preferences = args.iter().any(|s| s == "--settings");
    let dir = dir.unwrap_or_else(config::directory);
    let Some(session) = session::Session::start(&dir, preferences) else {
        return;
    };
    #[cfg(target_os = "macos")]
    let graphics = match Graphics::new(false) {
        Ok(graphics) => graphics,
        Err(error) => {
            eprintln!("DePet: {error}");
            return;
        }
    };
    #[cfg(windows)]
    let Ok(graphics) = Graphics::new(args.iter().any(|s| s == "--software-3d")) else {
        use windows_sys::{
            Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
            w,
        };
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                w!("无法启动 Direct3D 11 和 Windows 软件渲染器，请检查显示驱动。"),
                w!("DePet"),
                MB_ICONERROR,
            );
        }
        return;
    };
    let launch = Launch {
        preferences,
        dir,
        graphics,
    };
    let app = gpui_platform::application();
    #[cfg(target_os = "macos")]
    let app = {
        // GPUI maps this initial windowing request to NSApplication's accessory policy.
        let app = app.with_windowing(WindowingRequest::Headless);
        let reopen = session.reopen.clone();
        app.on_reopen(move |_| reopen.set(true));
        app
    };
    app.run(move |cx: &mut App| {
        #[cfg(target_os = "macos")]
        preferences::bind_keys(cx);
        let options = popup_options(cx);
        cx.open_window(options, move |window, cx| {
            let id = window.window_handle().window_id();
            cx.on_window_closed(move |cx, closed| {
                if id == closed {
                    cx.quit();
                }
            })
            .detach();
            cx.new(|cx| Companion::new(window, launch, session, cx))
        })
        .detach_and_log_err(cx);
    });
}

fn popup_options(cx: &mut App) -> WindowOptions {
    let bounds = Bounds::centered(None, size(px(SIDE), px(SIDE)), cx);
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        kind: WindowKind::PopUp,
        titlebar: None,
        focus: false,
        show: false,
        is_resizable: false,
        #[cfg(target_os = "macos")]
        is_movable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        inactive_frame_interval: None,
        ..Default::default()
    }
}

#[cfg(test)]
mod scheduling_tests {
    use super::{Cadence, Power, eco_mode, next_deadline};
    use std::time::{Duration, Instant};
    #[test]
    fn timer_jitter_cancels_out_and_stalls_do_not_queue_missed_frames() {
        let start = Instant::now();
        for rate in [Cadence::Idle, Cadence::Rest] {
            let period = rate.period(true, false);
            let mut next = start;
            for _ in 0..600 {
                next = next_deadline(next + Duration::from_millis(9), next, period);
            }
            assert_eq!(next, start + period * 600);
            let after_sleep = next + Duration::from_secs(1800);
            assert_eq!(
                next_deadline(after_sleep, next, period),
                after_sleep + period
            );
        }
    }
    #[test]
    fn battery_and_explicit_override_select_monotonic_frame_budgets() {
        for battery in [false, true] {
            for software in [false, true] {
                assert_eq!(
                    eco_mode(Power::Auto, battery, software),
                    battery || software
                );
                assert!(eco_mode(Power::Eco, battery, software));
                assert!(!eco_mode(Power::Smooth, battery, software));
            }
        }
        let states = [Cadence::Motion, Cadence::Walk, Cadence::Idle, Cadence::Rest];
        for software in [false, true] {
            for rate in states {
                assert!(rate.period(true, software) > rate.period(false, software));
            }
            for eco in [false, true] {
                assert!(states.map(|r| r.period(eco, software)).is_sorted());
            }
        }
        assert_eq!(Cadence::Idle.period(true, true), Duration::from_millis(200));
        assert_eq!(
            Cadence::Idle.period(true, false),
            Duration::from_millis(100)
        );
    }
}
