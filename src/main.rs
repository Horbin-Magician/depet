//! DePet — an offline, non-activating Windows companion.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod audio;
mod desktop;
mod diagnostics;
mod drag;
mod graphics;
mod mask;
mod native;
mod orbit;
mod overlay;
mod persist;
mod preferences;
mod screen;
mod session;
mod shadow;
mod startup;
mod tray;
mod visibility;

use depet::{
    behavior::{Action, Pet},
    config::{self, Settings, Store},
};
use depet::{model::SIDE, rig};
use desktop::Desktop;
use diagnostics::Diagnostics;
use gpui::{prelude::*, *};
use graphics::{Graphics, Sprite};
use native::Event;
use overlay::Overlay;
use preferences::Preferences;
use screen::{FOOT, Screen, cursor};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

struct Launch {
    graphics: Graphics,
    probe: bool,
    raw: bool,
    preferences: bool,
    diagnostics: Option<Diagnostics>,
    dir: PathBuf,
}

struct Companion {
    diagnostics: Option<Diagnostics>,
    voice: audio::Voice,
    preferences: Option<WindowHandle<Preferences>>,
    opening_prefs: bool,
    overlay: Option<Entity<Overlay>>,
    opening_overlay: bool,
    session: Option<session::Session>,
    rig: rig::Rig,
    state: Pet,
    last: Instant,
    desktop: Desktop,
    screen: Screen,
    store: Option<persist::Writer>,
    check_screen: Instant,
    next_save: Instant,
    next_tick: Instant,
    frame_pending: bool,
    vsync: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Cadence {
    Motion,
    Walk,
    Idle,
    Sleep,
    Hidden,
}

impl Cadence {
    fn period(self) -> Duration {
        Duration::from_micros(match self {
            Self::Motion => 16_667,
            Self::Walk => 33_333,
            Self::Idle => 66_667,
            Self::Sleep | Self::Hidden => 200_000,
        })
    }
}

impl Companion {
    fn new(
        window: &Window,
        launch: Launch,
        session: Option<session::Session>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (store, settings) = if launch.diagnostics.is_some() {
            (None, Diagnostics::settings())
        } else if launch.probe {
            (None, Settings::default())
        } else {
            let (store, settings) = Store::load(&launch.dir);
            (Some(persist::Writer::new(store)), settings)
        };
        let screen = Screen::resolve(settings.location.unwrap_or([0, 0]), settings.zoom)
            .expect("primary work area");
        let world = screen.world();
        let x = screen.start_x(settings.location);
        let seed = if launch.diagnostics.is_some() {
            0xdefe7
        } else {
            rand::random()
        };
        let mut state = Pet::new(world, x, settings.mode, seed);
        if settings.location.is_some() {
            state.drop_at(x, 0., [0.; 2]);
        }
        let initial = (!launch.probe).then(|| screen.place(state.body));
        let desktop = Desktop::new(
            window,
            !launch.raw,
            initial,
            settings,
            false,
            launch.diagnostics.is_some(),
            launch.graphics,
        );
        if launch.preferences {
            desktop.native.emit(Event::Preferences);
        }
        cx.spawn_in(window, async move |this, cx| {
            let mut delay = Duration::from_millis(16);
            loop {
                cx.background_executor().timer(delay).await;
                let Ok(Ok(next)) = cx.update(|window, cx| {
                    this.update(cx, |view, cx| view.advance(window, cx, false))
                }) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        let now = Instant::now();
        Self {
            diagnostics: launch.diagnostics,
            session,
            voice: audio::Voice::default(),
            preferences: None,
            opening_prefs: false,
            overlay: None,
            opening_overlay: false,
            rig: rig::Rig::default(),
            state,
            last: now,
            desktop,
            screen,
            store,
            check_screen: now,
            next_save: now + Duration::from_secs(1),
            next_tick: now,
            frame_pending: false,
            vsync: false,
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
            let period = rate.period();
            self.next_tick = if self.vsync && now.duration_since(self.next_tick) < period / 2 {
                self.next_tick + period
            } else {
                now + period
            };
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
        if let Some(instance) = &self.session {
            if instance.requested() {
                native.summon();
            }
            if instance.settings_requested() {
                native.emit(Event::Preferences);
            }
        }
        let events = std::mem::take(&mut *native.events.borrow_mut());
        if native.probe {
            if !native.visible() {
                return Cadence::Hidden;
            }
            self.rig.age += dt;
            self.rig.golden = native.golden.get();
            self.rig.held = if native.dragging() { 1. } else { 0. };
            cx.notify();
            return Cadence::Walk;
        }
        let turning = native.orbit.borrow_mut().advance(dt);
        if let Some(h) = self.preferences
            && h.update(cx, |view, _, cx| view.refresh(cx)).is_err()
        {
            self.preferences = None;
        }
        let mut settings = native.settings.get();
        native.check_fullscreen(now, self.screen);
        let cursor = if self.diagnostics.is_some() {
            None
        } else {
            cursor()
        };
        if now >= self.check_screen && !native.pressed() {
            let anchor = self.screen.location(self.state.body.x);
            if let Some(screen) = Screen::resolve(anchor, settings.zoom)
                && screen != self.screen
            {
                self.state.resize(screen.world(), screen.local(anchor)[0]);
                self.screen = screen;
            }
            self.check_screen = now + Duration::from_millis(500);
        }
        self.state.set_mode(settings.mode);
        let mut dropped = false;
        for event in events {
            match event {
                Event::Preferences => {
                    if let Some(h) = self.preferences {
                        let _ = h.update(cx, |_, w, _| desktop::show_preferences(w));
                    } else if !self.opening_prefs {
                        self.opening_prefs = true;
                        let owner = native.clone();
                        let graphics = self.desktop.graphics.clone();
                        let available = cx.primary_display().map(|d| d.visible_bounds().size);
                        let width =
                            available.map_or(496., |a| (a.width.as_f32() - 16.).clamp(410., 496.));
                        let height =
                            available.map_or(620., |a| (a.height.as_f32() - 48.).clamp(320., 620.));
                        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
                        let options = WindowOptions {
                            window_bounds: Some(WindowBounds::Windowed(bounds)),
                            titlebar: Some(TitlebarOptions {
                                title: Some("DePet · 偏好设置".into()),
                                ..Default::default()
                            }),
                            is_resizable: false,
                            ..Default::default()
                        };
                        let task = cx.open_window(options, move |w, cx| {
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
                Event::Yarn => self.state.toggle_ball(),
                Event::Tap => self.state.touch(false),
                Event::Stroke => self.state.touch(true),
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
                    if let Some(screen) = Screen::resolve(cursor.unwrap_or([0, 0]), settings.zoom) {
                        self.screen = screen;
                        self.state
                            .resize(screen.world(), screen.world().width * 0.5);
                        self.state.recall(screen.world().width * 0.5);
                    }
                }
                Event::Release {
                    cursor,
                    anchor,
                    velocity,
                } => {
                    if let Some(screen) = Screen::resolve(cursor, settings.zoom) {
                        self.screen = screen;
                        let [x, y] = screen.local(anchor);
                        self.state.resize(screen.world(), x);
                        self.state.drop_at(x, y, velocity.map(|v| v / screen.scale));
                        dropped = true;
                    }
                }
            }
        }
        if native.dragging() {
            self.state.hold();
        } else if self.state.action == Action::Held
            && let Some(pos) = native.position()
        {
            let anchor = [
                pos.x + pos.side / 2,
                pos.y + (FOOT * pos.side as f32 / SIDE).round() as i32,
            ];
            let [x, y] = self.screen.local(anchor);
            self.state.drop_at(x, y, [0.; 2]);
        }
        if !native.visible() {
            self.voice.stop();
            self.state.sound = None;
            if let Some(layer) = &self.overlay {
                layer.read(cx).hide();
            }
            self.save_if_due(now);
            if turning && self.preferences.is_some() {
                return Cadence::Idle;
            }
            return Cadence::Hidden;
        }
        let local = if let Some(test) = &mut self.diagnostics {
            test.drive(now, &mut self.state, &mut settings)
        } else {
            cursor
                .filter(|&p| self.screen.contains(p))
                .map(|p| self.screen.local(p))
        };
        let ball_held = self
            .overlay
            .as_ref()
            .is_some_and(|layer| layer.read(cx).input(&mut self.state, self.screen));
        if !ball_held && (!native.pressed() || native.dragging()) {
            self.state
                .tick(if dropped { 0. } else { dt }, &settings, local);
        }
        if !self.voice.update(self.state.sound.take(), settings) {
            native.issue.set(Some("音效播放失败，请检查音频设备"));
        }
        self.rig.update(&self.state, dt.min(0.16));
        native.update_menu(
            self.state.action == Action::Sleep,
            self.state.ball.is_some(),
        );
        if let Some(layer) = &self.overlay {
            layer.update(cx, |overlay, cx| {
                overlay.sync(&self.state, self.screen, settings, native.pass(), cx)
            });
        } else if !self.opening_overlay
            && (self.state.ball.is_some()
                || self.state.action == Action::Purr
                || (self.state.action == Action::Sleep && settings.mode != config::Mode::Quiet))
        {
            self.opening_overlay = true;
            let at = self.screen.place(self.state.body);
            let options = popup_options(cx);
            let passive = self.diagnostics.is_some();
            let graphics = self.desktop.graphics.clone();
            let task = cx.open_window(options, move |window, cx| {
                cx.new(|_| Overlay::new(window, at, passive, graphics))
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
        let mut moving_window = false;
        let placement = self.screen.place(self.state.body);
        native.update_shadow(placement, self.screen.work[3]);
        if !native.pressed() {
            moving_window = native.schedule(placement);
            settings.location = Some(self.screen.location(self.state.resting_x()));
            native.settings.set(settings);
        }
        self.save_if_due(now);
        // The deferred WM_MOVE will invalidate the GPUI window. On a 30 Hz
        // walk, painting immediately as well would submit every pose twice.
        if self.state.action != Action::Walk || self.state.ball.is_some() || !moving_window {
            cx.notify();
        }
        // Finish short pose blends at full rate even when the next action
        // would otherwise select an idle cadence.
        if turning || self.state.ball.is_some() || self.state.elapsed < 0.2 {
            return Cadence::Motion;
        }
        match self.state.action {
            Action::Sleep if self.state.elapsed > 1. => Cadence::Sleep,
            Action::Sit | Action::Watch => Cadence::Idle,
            Action::Walk => Cadence::Walk,
            _ => Cadence::Motion,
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
        if let Some(store) = &mut self.store {
            if !store.submit(native.settings.get(), moving) {
                native.issue.set(Some(ERROR));
            } else if native.issue.get() == Some(ERROR) {
                native.issue.set(None);
            }
        }
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        if let Some(store) = &mut self.store {
            store.finish(self.desktop.native.settings.get());
        }
    }
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        if let Some(test) = &mut self.diagnostics {
            test.rendered();
        }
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
    let diagnostics = if let Some(v) = args.windows(2).find(|v| v[0] == "--benchmark") {
        let Some(ref dir) = dir else {
            return;
        };
        let Ok(test) = Diagnostics::create(dir, &v[1].to_string_lossy()) else {
            return;
        };
        Some(test)
    } else {
        None
    };
    let probe = args
        .iter()
        .any(|s| s == "--probe" || s == "--clip" || s == "--raw");
    let preferences = args.iter().any(|s| s == "--settings");
    let dir = dir.unwrap_or_else(config::directory);
    let session = if probe {
        None
    } else {
        let Some(instance) = session::Session::start(&dir, preferences) else {
            return;
        };
        Some(instance)
    };
    let Ok(graphics) = Graphics::new(args.iter().any(|s| s == "--software-3d")) else {
        if diagnostics.is_none() && !probe {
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
        }
        return;
    };
    let launch = Launch {
        probe,
        raw: args.iter().any(|s| s == "--raw"),
        preferences,
        dir,
        diagnostics,
        graphics,
    };
    gpui_platform::application().run(move |cx: &mut App| {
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
        window_background: WindowBackgroundAppearance::Transparent,
        inactive_frame_interval: None,
        ..Default::default()
    }
}
