//! Main-thread AppKit bridge. Callbacks queue commands and wake GPUI without
//! borrowing the app. The panel clears its owner before removing monitors.
pub use crate::input::{Event, Role};
use crate::{
    drag::{Drag, Trail},
    orbit::Orbit,
    screen::{Placement, Screen},
    visibility::{self, Visibility},
};
use depet::{
    behavior::Trick,
    config::{Appearance, Mode, Settings},
    interaction::Zone,
    model::Model,
    rig::Rig,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    ffi::c_void,
    rc::Rc,
    time::{Duration, Instant},
};

type Panel = *mut c_void;
unsafe extern "C" {
    fn depet_install(
        view: Panel,
        yarn: bool,
        callback: extern "C" fn(*const c_void, i32, i32, i32),
        owner: *const c_void,
    ) -> Panel;
    fn depet_remove(panel: Panel);
    fn depet_add_trick(panel: Panel, tag: i32, title: *const std::ffi::c_char);
    fn depet_hotkey(panel: Panel, enabled: bool) -> bool;
    fn depet_panel(
        panel: Panel,
        x: i32,
        y: i32,
        side: i32,
        visible: bool,
        pass: bool,
        topmost: bool,
        opacity: u8,
    );
    fn depet_menu(
        panel: Panel,
        mode: i32,
        asleep: bool,
        yarn: bool,
        audio: bool,
        manual: bool,
        visible: bool,
        canine: bool,
    );
    fn depet_mask(panel: Panel, pixels: *const u8, side: usize, bounds: *const usize);
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Menu {
    mode: Mode,
    asleep: bool,
    yarn: bool,
    audio: bool,
    manual: bool,
    visible: bool,
    canine: bool,
}

pub struct Native {
    panel: Cell<Panel>,
    role: Role,
    placement: Cell<Placement>,
    visibility: Cell<Visibility>,
    next_poll: Cell<Instant>,
    menu: Cell<Option<Menu>>,
    manual_pass: Cell<bool>,
    yielding: Cell<bool>,
    hotkey: Cell<bool>,
    drag: Cell<Option<Drag>>,
    trail: RefCell<Trail>,
    rubbing: Cell<Option<(Instant, i32, i32, u8)>>,
    pub orbit: RefCell<Orbit>,
    pub presented: Cell<Option<(Rig, f32)>>,
    pub planner: RefCell<depet::timer::Planner>,
    pub settings: Cell<Settings>,
    pub issue: Cell<Option<&'static str>>,
    pub events: RefCell<Vec<Event>>,
    pub wake: OnceCell<async_channel::Sender<()>>,
}

impl Drop for Native {
    fn drop(&mut self) {
        if !self.panel.get().is_null() {
            unsafe { depet_remove(self.panel.get()) };
        }
    }
}

extern "C" fn input(owner: *const c_void, command: i32, x: i32, y: i32) {
    // The stable Rc allocation owns the panel. Its main-thread Drop clears
    // panel.owner synchronously before the allocation can be reclaimed.
    let native = unsafe { &*owner.cast::<Native>() };
    match command {
        20 | 21 => native.begin([x, y], command == 21),
        22 | 23 | 25 => native.drag_to([x, y], command != 22, command == 25),
        24 => native.hover([x, y]),
        30 | 31 => native.transition(|v| v.lock(command == 30)),
        32 | 33 => native.transition(|v| v.suspend(command == 32)),
        _ => native.command(command),
    }
}

impl Native {
    fn new(role: Role, initial: Placement, settings: Settings) -> Self {
        Self {
            panel: Cell::default(),
            role,
            placement: Cell::new(initial),
            visibility: Cell::default(),
            next_poll: Cell::new(Instant::now()),
            menu: Cell::default(),
            manual_pass: Cell::default(),
            yielding: Cell::default(),
            hotkey: Cell::default(),
            drag: Cell::default(),
            trail: RefCell::default(),
            rubbing: Cell::default(),
            orbit: RefCell::default(),
            presented: Cell::default(),
            planner: RefCell::default(),
            settings: Cell::new(settings),
            issue: Cell::default(),
            events: RefCell::default(),
            wake: OnceCell::new(),
        }
    }

    pub fn install(view: Panel, role: Role, initial: Placement, settings: Settings) -> Rc<Self> {
        let state = Rc::new(Self::new(role, initial, settings));
        let panel =
            unsafe { depet_install(view, role == Role::Yarn, input, Rc::as_ptr(&state).cast()) };
        assert!(!panel.is_null(), "Cannot install AppKit panel");
        state.panel.set(panel);
        if role == Role::Yarn {
            state.transition(Visibility::hide);
        } else {
            for (i, trick) in Trick::ALL.into_iter().enumerate() {
                let title = std::ffi::CString::new(trick.label()).unwrap();
                unsafe { depet_add_trick(panel, 40 + i as i32, title.as_ptr()) };
            }
            state.configure(settings);
        }
        state
    }

    pub fn mask(&self, bgra: &[u8], side: usize, bounds: [usize; 4]) {
        assert!((1..=4096).contains(&side) && bgra.len() == side * side * 4);
        assert!(bounds.iter().all(|&v| v <= side));
        unsafe { depet_mask(self.panel.get(), bgra.as_ptr(), side, bounds.as_ptr()) };
    }

    pub fn wake_up(&self) {
        if let Some(tx) = self.wake.get() {
            let _ = tx.try_send(());
        }
    }

    pub fn emit(&self, event: Event) {
        self.events.borrow_mut().push(event);
        self.wake_up();
    }

    pub fn pressed(&self) -> bool {
        self.drag.get().is_some()
    }
    pub fn dragging(&self) -> bool {
        self.drag.get().is_some_and(|drag| drag.moving) && !self.orbit.borrow().grabbed()
    }
    pub fn position(&self) -> Option<Placement> {
        Some(self.placement.get())
    }
    pub fn visible(&self) -> bool {
        self.visibility.get().visible()
    }
    pub fn pass(&self) -> bool {
        self.manual_pass.get() || self.yielding.get()
    }

    pub fn schedule(&self, p: Placement) -> bool {
        if !self.pressed() && self.placement.replace(p) != p {
            self.apply();
        }
        // Unlike Win32, moving an NSPanel doesn't guarantee a repaint.
        false
    }

    fn apply(&self) {
        let p = self.placement.get();
        let s = self.settings.get();
        let opacity = if self.yielding.get() {
            s.opacity.min(24)
        } else {
            s.opacity
        };
        if self.pass() || !self.visible() {
            self.cancel();
        }
        if self.panel.get().is_null() {
            return;
        }
        unsafe {
            depet_panel(
                self.panel.get(),
                p.x,
                p.y,
                p.side,
                self.visible(),
                self.pass(),
                s.topmost,
                opacity,
            )
        };
        if self.role == Role::Pet {
            let menu = self.menu.get().unwrap_or_default();
            self.update_menu(menu.asleep, menu.yarn);
        }
    }

    pub fn update_menu(&self, asleep: bool, yarn: bool) {
        let s = self.settings.get();
        let m = Menu {
            mode: s.mode,
            audio: s.audio,
            asleep,
            yarn,
            manual: self.manual_pass.get(),
            visible: self.visible(),
            canine: s.appearance == Appearance::Westie,
        };
        if self.menu.replace(Some(m)) != Some(m) {
            unsafe {
                depet_menu(
                    self.panel.get(),
                    m.mode as i32,
                    asleep,
                    yarn,
                    m.audio,
                    m.manual,
                    m.visible,
                    m.canine,
                )
            };
        }
    }

    fn transition(&self, update: impl FnOnce(&mut Visibility)) {
        let mut state = self.visibility.get();
        update(&mut state);
        if self.visibility.replace(state).visible() != state.visible() {
            self.apply();
            self.wake_up();
        }
    }

    pub fn check_fullscreen(&self, now: Instant, screen: Screen) {
        if now < self.next_poll.get() || self.pressed() {
            return;
        }
        self.next_poll.set(now + Duration::from_millis(250));
        let enabled = self.settings.get().hide_fullscreen;
        let covered = enabled && visibility::fullscreen(screen);
        self.transition(|v| v.check(now, enabled, covered));
    }

    pub fn configure(&self, settings: Settings) {
        let mut settings = settings.checked();
        self.issue.set(None);
        if self.hotkey.get() != settings.shortcut {
            if !unsafe { depet_hotkey(self.panel.get(), settings.shortcut) } {
                settings.shortcut = false;
                self.issue.set(Some("召回快捷键已被占用"));
            }
            self.hotkey.set(settings.shortcut);
        }
        let old = self.settings.replace(settings);
        if settings.mode != old.mode || settings.mode == Mode::Quiet {
            self.yielding.set(false);
            self.manual_pass.set(settings.mode == Mode::Quiet);
        }
        self.apply();
        self.wake_up();
    }

    pub fn yield_input(&self, active: bool) {
        if self.yielding.replace(active) != active {
            self.apply();
        }
    }

    pub fn overlay(&self, visible: bool, pass: bool) {
        let changed = self.manual_pass.replace(pass) != pass;
        if self.visible() != visible {
            self.transition(if visible {
                Visibility::reveal
            } else {
                Visibility::hide
            });
        } else if changed {
            self.apply();
        }
    }

    pub fn sync_overlay_style(&self, settings: Settings) {
        let old = self.settings.replace(settings);
        if old.topmost != settings.topmost || old.opacity != settings.opacity {
            self.apply();
        }
    }

    pub fn summon(&self) {
        self.command(3);
    }

    fn command(&self, code: i32) {
        self.cancel();
        let mut s = self.settings.get();
        match code {
            1 if self.visible() => self.transition(Visibility::hide),
            1..=3 => {
                s.restore();
                self.settings.set(s);
                self.manual_pass.set(code == 2 && !self.manual_pass.get());
                self.yielding.set(false);
                self.transition(Visibility::reveal);
                self.apply();
                if code == 3 {
                    self.orbit.replace(Orbit::default());
                    self.emit(Event::Recall);
                } else if code == 1 {
                    self.emit(Event::Restore);
                }
            }
            4 => self.emit(Event::Exit),
            10 => self.emit(Event::Stroke(Zone::Head)),
            11 => self.emit(Event::Sleep),
            12 => self.emit(Event::Roll),
            13 => self.emit(Event::Yarn),
            14 => {
                s.audio = !s.audio;
                self.configure(s);
            }
            15 => self.emit(Event::Preferences),
            16 => self.orbit.borrow_mut().turn(),
            40..=47 => self.emit(Event::Trick(Trick::ALL[(code - 40) as usize])),
            100..=103 => {
                s.select(Mode::ALL[(code - 100) as usize]);
                self.manual_pass.set(false);
                self.configure(s);
                self.transition(Visibility::reveal);
            }
            115 | 130 | 160 => {
                s.quiet_for((code - 100) as u8, depet::config::unix_seconds());
                self.configure(s);
            }
            _ => return,
        }
        self.wake_up();
    }

    fn zone(&self, at: [f32; 2]) -> Zone {
        self.presented
            .get()
            .map_or(Zone::Head, |(rig, yaw)| Model::touch_zone(&rig, yaw, at))
    }

    fn begin(&self, at: [i32; 2], orbit: bool) {
        self.cancel();
        self.rubbing.set(None);
        let p = self.placement.get();
        self.drag.set(Some(Drag::new(at, [p.x, p.y], p.side, 1.)));
        self.trail.borrow_mut().add(Instant::now(), at);
        if orbit && self.role == Role::Pet {
            self.orbit.borrow_mut().start_grab(at[0]);
        }
        self.wake_up();
    }

    fn cancel(&self) {
        if self.drag.take().is_some() {
            self.orbit.borrow_mut().release();
            self.trail.replace(Trail::default());
            self.wake_up();
        }
    }

    fn drag_to(&self, cursor: [i32; 2], released: bool, double: bool) {
        let Some(mut drag) = self.drag.get() else {
            return;
        };
        let target = drag.target(cursor, drag.side);
        self.drag.set(Some(drag));
        if self.orbit.borrow().grabbed() {
            if drag.moving {
                self.orbit.borrow_mut().drag(cursor[0], drag.side);
            } else if released {
                self.orbit.replace(Orbit::default());
            }
        } else {
            self.trail.borrow_mut().add(Instant::now(), cursor);
            if let Some([x, y]) = target {
                let placement = Placement {
                    x,
                    y,
                    side: drag.side,
                };
                self.placement.set(placement);
                self.apply();
                if released {
                    self.emit(Event::Release {
                        cursor,
                        placement,
                        velocity: self.trail.borrow().velocity(),
                    });
                }
            } else if released {
                self.emit(if double {
                    Event::Jump
                } else {
                    Event::Tap(self.zone(drag.offset))
                });
            }
        }
        if released {
            self.cancel();
        }
        self.wake_up();
    }

    fn hover(&self, [x, y]: [i32; 2]) {
        let now = Instant::now();
        let (at, anchor, sign, n) = self.rubbing.get().unwrap_or((now, x, 0, 0));
        if self.rubbing.get().is_none() || now.duration_since(at).as_millis() > 750 {
            self.rubbing.set(Some((now, x, 0, 0)));
            self.wake_up();
        } else if x.abs_diff(anchor) > 14 {
            let dir = (x - anchor).signum();
            let changes = n + u8::from(sign != 0 && sign != dir);
            if changes >= 3 {
                let p = self.placement.get();
                let relative = [x - p.x, y - p.y].map(|v| v as f32 / p.side as f32);
                self.emit(Event::Stroke(self.zone(relative)));
                self.rubbing.set(None);
            } else {
                self.rubbing.set(Some((now, x, dir, changes)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pet() -> Native {
        Native::new(
            Role::Pet,
            Placement {
                x: -240,
                y: 100,
                side: 180,
            },
            Settings::default(),
        )
    }

    #[test]
    fn recall_restores_interaction_without_overriding_screen_lock() {
        let n = pet();
        n.command(102);
        n.command(115);
        assert!(n.pass());
        assert_eq!(n.settings.get().mode, Mode::Quiet);
        n.command(1);
        n.transition(|v| v.lock(true));
        n.summon();
        assert!(!n.visible());
        n.transition(|v| v.lock(false));
        assert!(n.visible() && !n.pass());
        assert_eq!(n.settings.get().mode, Mode::Stay);
        assert_eq!(n.settings.get().quiet_until, 0);
        assert!(matches!(n.events.take().as_slice(), [Event::Recall]));
    }

    #[test]
    fn orbit_is_independent_of_drag_and_click() {
        let n = pet();
        let initial = n.position().unwrap();
        n.begin([-150, 190], true);
        n.drag_to([-60, 190], true, false);
        assert!((n.orbit.borrow().angle() - std::f32::consts::PI).abs() < 0.001);
        assert_eq!(n.position(), Some(initial));
        assert!(n.events.borrow().is_empty());
        n.begin([-150, 190], true);
        n.drag_to([-150, 190], true, false);
        assert_eq!(n.orbit.borrow().angle(), 0.);
        n.begin([-150, 190], false);
        n.drag_to([65, 70], false, false);
        assert!(n.dragging());
        n.schedule(initial);
        n.drag_to([65, 70], true, false);
        assert!(!n.pressed());
        assert!(matches!(
            n.events.take().as_slice(),
            [Event::Release {
                placement: Placement {
                    x: -25,
                    y: -20,
                    side: 180
                },
                ..
            }]
        ));
    }

    #[test]
    fn taps_gestures_and_yarn_commands_stay_distinct() {
        let n = pet();
        for double in [false, true] {
            n.begin([-150, 190], false);
            n.drag_to([-149, 190], true, double);
        }
        for x in [-150, -130, -150, -130, -150] {
            n.hover([x, 190]);
        }
        n.command(13);
        assert!(matches!(
            n.events.take().as_slice(),
            [Event::Tap(_), Event::Jump, Event::Stroke(_), Event::Yarn]
        ));
    }
}
