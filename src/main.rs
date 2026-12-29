//! DePet — an offline, non-activating Windows companion.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod audio;
mod desktop;
mod drag;
mod geometry;
mod native;
mod overlay;
use overlay::Overlay;
mod rig;
mod screen;
mod session;
mod tray;

use depet::{
    behavior::{Action, Pet},
    config::{self, Settings, Store},
};
use desktop::Desktop;
use geometry::{Frame, RIM, SIDE, Shape};
use gpui::{prelude::*, *};
use native::Event;
use screen::{FOOT, Screen, cursor};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

struct Launch {
    probe: bool,
    raw: bool,
    dir: PathBuf,
}

struct Companion {
    voice: audio::Voice,
    overlay: Option<Entity<Overlay>>,
    opening_overlay: bool,
    session: Option<session::Session>,
    rig: rig::Rig,
    state: Pet,
    last: Instant,
    desktop: Desktop,
    screen: Screen,
    store: Option<Store>,
    check_screen: Instant,
    next_save: Instant,
}

impl Companion {
    fn new(
        window: &Window,
        launch: Launch,
        session: Option<session::Session>,
        cx: &mut Context<Self>,
    ) -> Self {
        let (store, settings) = if launch.probe {
            (None, Settings::default())
        } else {
            let (store, settings) = Store::load(&launch.dir);
            (Some(store), settings)
        };
        let screen = Screen::resolve(settings.location.unwrap_or([0, 0]), settings.zoom)
            .expect("primary work area");
        let world = screen.world();
        let x = settings
            .location
            .filter(|&at| screen.contains(at))
            .map_or(world.width * 0.74, |at| screen.local(at)[0]);
        let mut state = Pet::new(world, x, settings.mode, rand::random());
        if settings.location.is_some() {
            state.drop_at(x, 0., [0.; 2]);
        }
        let initial = (!launch.probe).then(|| screen.place(state.body));
        let desktop = Desktop::new(window, !launch.raw, initial, settings, false);
        cx.spawn(async move |this, cx| {
            let mut delay = 16;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let Ok(next) = this.update(cx, |view, cx| view.tick(cx)) else {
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
        }
    }

    fn tick(&mut self, cx: &mut Context<Self>) -> u64 {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        let native = &self.desktop.native;
        if self
            .session
            .as_ref()
            .is_some_and(session::Session::requested)
        {
            native.summon();
        }
        let events = std::mem::take(&mut *native.events.borrow_mut());
        if native.probe {
            if !native.visible() {
                return 250;
            }
            self.rig.age += dt;
            self.rig.golden = native.golden.get();
            self.rig.held = if native.dragging() { 1. } else { 0. };
            cx.notify();
            return 33;
        }
        let mut settings = native.settings.get();
        let cursor = cursor();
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
                Event::Release { anchor, velocity } => {
                    if let Some(screen) = Screen::resolve(cursor.unwrap_or(anchor), settings.zoom) {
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
            return 200;
        }
        let local = cursor
            .filter(|&p| self.screen.contains(p))
            .map(|p| self.screen.local(p));
        let ball_held = self
            .overlay
            .as_ref()
            .is_some_and(|layer| layer.read(cx).input(&mut self.state, self.screen));
        if !ball_held && (!native.pressed() || native.dragging()) {
            self.state
                .tick(if dropped { 0. } else { dt }, &settings, local);
        }
        self.voice.update(self.state.sound.take(), settings);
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
                || matches!(self.state.action, Action::Purr | Action::Sleep))
        {
            self.opening_overlay = true;
            let at = self.screen.place(self.state.body);
            let options = popup_options(cx);
            let task = cx.open_window(options, move |window, cx| {
                cx.new(|_| Overlay::new(window, at))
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
        if !native.pressed() {
            native.schedule(self.screen.place(self.state.body));
            settings.location = Some(self.screen.location(self.state.body.x));
            native.settings.set(settings);
        }
        if now >= self.next_save
            && !matches!(
                self.state.action,
                Action::Held | Action::Air | Action::Walk | Action::Run
            )
        {
            self.save();
            self.next_save = now + Duration::from_secs(2);
        }
        cx.notify();
        if self.state.ball.is_some() {
            return 15;
        }
        match self.state.action {
            Action::Sleep if self.state.elapsed > 1. => 200,
            Action::Sit | Action::Watch => 66,
            Action::Walk => 32,
            _ => 15,
        }
    }

    fn save(&mut self) {
        if let Some(store) = &mut self.store {
            let _ = store.save(self.desktop.native.settings.get());
        }
    }
}

impl Drop for Companion {
    fn drop(&mut self) {
        self.save();
    }
}

fn paint(window: &mut Window, shape: &Shape, border: bool, scale: f32) {
    let points: Vec<_> = shape
        .points
        .iter()
        .map(|&[x, y]| point(px(x * scale), px(y * scale)))
        .collect();
    let (mut builder, color) = if border {
        (PathBuilder::stroke(px(2. * RIM * scale)), 0xfff8e9)
    } else {
        (PathBuilder::fill(), shape.color)
    };
    builder.add_polygon(&points, true);
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(color));
    }
}

impl Render for Companion {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = Frame::pose(&self.rig);
        let scale = window.viewport_size().width.as_f32() / SIDE;
        self.desktop
            .sync_mask(&frame, window.scale_factor() * scale);
        art(frame, scale)
    }
}
fn art(frame: Frame, scale: f32) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            for shape in &frame.parts {
                paint(window, shape, true, scale);
            }
            for shape in frame.parts.iter().chain(&frame.details) {
                paint(window, shape, false, scale);
            }
        },
    )
    .size_full()
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let launch = Launch {
        probe: args
            .iter()
            .any(|s| s == "--probe" || s == "--clip" || s == "--raw"),
        raw: args.iter().any(|s| s == "--raw"),
        dir: args
            .windows(2)
            .find(|v| v[0] == "--data-dir")
            .map(|v| PathBuf::from(&v[1]))
            .unwrap_or_else(config::directory),
    };
    let session = if launch.probe {
        None
    } else {
        let Some(instance) = session::Session::start(&launch.dir) else {
            return;
        };
        Some(instance)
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
        ..Default::default()
    }
}
