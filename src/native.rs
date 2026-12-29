//! Native events run on GPUI's UI thread. Never borrow the GPUI app from a
//! subclass callback: changing capture or moving a window can re-enter it.
use crate::tray::{self, Action, Tray};
use crate::{
    drag::{Drag, Trail},
    orbit::Orbit,
    screen::{Placement, Screen},
    shadow::Shadow,
    visibility::{self, Visibility},
};
use depet::config::{Mode, Settings};
use depet::{interaction::Zone, model::Model, rig::Rig};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::ClientToScreen,
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    },
    UI::{
        HiDpi::GetDpiForWindow,
        Input::KeyboardAndMouse::{
            GetAsyncKeyState, GetCapture, GetDoubleClickTime, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT,
            MOD_SHIFT, RegisterHotKey, ReleaseCapture, SetCapture, UnregisterHotKey, VK_LBUTTON,
            VK_RBUTTON,
        },
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

const APPLY: u32 = WM_APP + 0x35;
const VISIBILITY: u32 = WM_APP + 0x36;
const AUTO_STYLE: u32 = WM_APP + 0x37;
const HOTKEY: i32 = 0x2510;
const DRAG_TIMER: usize = 0xd301;
const MOVE: u32 = WM_APP + 0x32;
const OVERLAY: u32 = WM_APP + 0x34;
const SUMMON: u32 = WM_APP + 0x33;

#[derive(Clone, Copy)]
pub enum Event {
    Release {
        cursor: [i32; 2],
        placement: Placement,
        velocity: [f32; 2],
    },
    Tap(Zone),
    Jump,
    Recall,
    Restore,
    Stroke(Zone),
    Roll,
    Yarn,
    Preferences,
    Explore,
    Sleep,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Pet,
    Yarn,
}

pub fn z_order(topmost: bool) -> HWND {
    if topmost {
        HWND_TOPMOST
    } else {
        HWND_NOTOPMOST
    }
}

pub struct Native {
    hwnd: HWND,
    drag: Cell<Option<Drag>>,
    pub orbit: RefCell<Orbit>,
    pub presented: Cell<Option<(Rig, f32)>>,
    pub planner: RefCell<depet::timer::Planner>,
    tray: Option<Tray>,
    shadow: Option<Shadow>,
    overlay: Cell<Option<(bool, bool)>>,
    pub settings: Cell<Settings>,
    visibility: Cell<Visibility>,
    next_poll: Cell<Instant>,
    hotkey: Cell<bool>,
    manual_pass: Cell<bool>,
    yielding: Cell<bool>,
    pub issue: Cell<Option<&'static str>>,
    pub events: RefCell<Vec<Event>>,
    pub wake: OnceCell<async_channel::Sender<()>>,
    pending: Cell<Option<Placement>>,
    trail: RefCell<Trail>,
    last_click: Cell<Option<(Instant, [i32; 2])>>,
    rubbing: Cell<Option<(Instant, i32, i32, u8)>>,
    last_hover: Cell<Option<Instant>>,
    role: Role,
}

impl Native {
    pub fn install(hwnd: HWND, settings: Settings, role: Role) -> Rc<Self> {
        let state = Rc::new(Self {
            hwnd,
            drag: Cell::new(None),
            orbit: RefCell::default(),
            presented: Cell::default(),
            planner: RefCell::default(),
            tray: (role == Role::Pet).then(|| Tray::new(hwnd)),
            shadow: if role == Role::Pet {
                Shadow::new()
            } else {
                None
            },
            overlay: Cell::default(),
            settings: Cell::new(settings),
            visibility: Cell::default(),
            next_poll: Cell::new(Instant::now()),
            hotkey: Cell::new(false),
            manual_pass: Cell::new(false),
            yielding: Cell::new(false),
            issue: Cell::new(None),
            events: RefCell::default(),
            wake: OnceCell::new(),
            pending: Cell::default(),
            trail: RefCell::default(),
            last_click: Cell::default(),
            rubbing: Cell::default(),
            last_hover: Cell::default(),
            role,
        });
        // The subclass owns one strong reference until WM_NCDESTROY.
        let data = Rc::into_raw(state.clone());
        unsafe {
            if SetWindowSubclass(hwnd, Some(subclass), 1, data as usize) == 0 {
                drop(Rc::from_raw(data));
                panic!("Cannot install the desktop window procedure");
            }
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        }
        if let Some(tray) = &state.tray
            && !tray.register()
        {
            state.restore_mode();
        }
        if role == Role::Pet {
            state.update_menu(false, false);
            state.configure(state.settings.get());
        }
        state
    }

    pub fn update_menu(&self, asleep: bool, yarn: bool) {
        let Some(tray) = &self.tray else {
            return;
        };
        tray.state.set(Some(tray::MenuState {
            manual_pass: self.manual_pass.get(),
            yarn,
            audio: self.settings.get().audio,
            mode: self.settings.get().mode,
            asleep,
        }));
    }

    pub fn present_shadow(
        &self,
        bgra: &[u8],
        below: Option<&[u8]>,
        side: i32,
        bounds: [usize; 4],
    ) -> bool {
        let Some(shadow) = &self.shadow else {
            return false;
        };
        let Some(placement) = self.position().filter(|p| p.side == side && self.visible()) else {
            shadow.hide();
            return true;
        };
        shadow.follow(
            self.hwnd,
            placement,
            self.effective_opacity(),
            bgra,
            below,
            bounds,
        )
    }

    pub fn summon(&self) {
        unsafe {
            PostMessageW(self.hwnd, SUMMON, 0, 0);
        }
    }

    pub fn emit(&self, event: Event) {
        self.events.borrow_mut().push(event);
        self.wake_up();
    }

    // Coalesce input bursts and return to Win32 before GPUI updates the scene.
    pub fn wake_up(&self) {
        if let Some(tx) = self.wake.get() {
            let _ = tx.try_send(());
        }
    }

    pub fn pressed(&self) -> bool {
        self.drag.get().is_some()
    }

    pub fn position(&self) -> Option<Placement> {
        let mut r = RECT::default();
        (unsafe { GetWindowRect(self.hwnd, &mut r) } != 0).then_some(Placement {
            x: r.left,
            y: r.top,
            side: r.right - r.left,
        })
    }

    // WM_MOVE can synchronously enter GPUI. Queue changes after its update
    // and coalesce outstanding placements, giving pointer capture priority.
    pub fn schedule(&self, p: Placement) -> bool {
        if self.pressed() || (self.pending.get().is_none() && self.position() == Some(p)) {
            return false;
        }
        if self.pending.replace(Some(p)).is_none()
            && unsafe { PostMessageW(self.hwnd, MOVE, 0, 0) } == 0
        {
            self.pending.set(None);
        }
        self.pending.get().is_some()
    }

    pub fn place_now(&self, p: Placement) {
        if self.pressed() {
            return;
        }
        unsafe {
            let flags = SWP_NOACTIVATE
                | SWP_NOZORDER
                | if self.position().is_some_and(|old| old.side == p.side) {
                    SWP_NOSIZE
                } else {
                    0
                };
            SetWindowPos(
                self.hwnd,
                std::ptr::null_mut(),
                p.x,
                p.y,
                p.side,
                p.side,
                flags,
            );
        }
    }

    fn restore_mode(&self) {
        let mut settings = self.settings.get();
        settings.restore();
        self.settings.set(settings);
    }

    pub fn visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd) != 0 }
    }

    fn transition(&self, update: impl FnOnce(&mut Visibility)) {
        let mut state = self.visibility.get();
        let old = state.visible();
        update(&mut state);
        self.visibility.set(state);
        if state.visible() != old {
            // ShowWindow may synchronously invoke GPUI callbacks. Always change
            // visibility after leaving a GPUI update and use the latest state.
            unsafe {
                PostMessageW(self.hwnd, VISIBILITY, 0, 0);
            }
        }
    }

    pub fn check_fullscreen(&self, now: Instant, screen: Screen) {
        if now < self.next_poll.get() || self.pressed() {
            return;
        }
        self.next_poll.set(now + Duration::from_millis(105));
        let enabled =
            self.settings.get().hide_fullscreen && self.tray.as_ref().is_some_and(Tray::ready);
        let covered = enabled && visibility::fullscreen(screen);
        self.transition(|v| v.check(now, enabled, covered));
    }

    pub fn pass(&self) -> bool {
        unsafe { GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 }
    }

    pub fn overlay(&self, visible: bool, pass: bool) {
        if self.overlay.replace(Some((visible, pass))) != Some((visible, pass)) {
            unsafe {
                PostMessageW(self.hwnd, OVERLAY, visible as usize, pass as isize);
            }
        }
    }

    pub fn sync_overlay_style(&self, settings: Settings) {
        let mut current = self.settings.get();
        if current.topmost != settings.topmost || current.opacity != settings.opacity {
            current.topmost = settings.topmost;
            current.opacity = settings.opacity;
            self.configure(current);
        }
    }

    pub fn configure(&self, mut settings: Settings) {
        settings = settings.checked();
        self.issue.set(None);
        if settings.mode == Mode::Quiet && self.tray.as_ref().is_some_and(|tray| !tray.ready()) {
            settings.restore();
            self.issue.set(Some("托盘未就绪，暂时无法开启勿扰"));
        }
        if self.hotkey.get() != settings.shortcut {
            unsafe {
                if settings.shortcut {
                    if RegisterHotKey(
                        self.hwnd,
                        HOTKEY,
                        MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                        68,
                    ) == 0
                    {
                        settings.shortcut = false;
                        self.issue.set(Some("召回快捷键已被占用"));
                    }
                } else {
                    UnregisterHotKey(self.hwnd, HOTKEY);
                }
            }
            self.hotkey.set(settings.shortcut);
        }
        let old = self.settings.replace(settings);
        let pass =
            settings.mode == Mode::Quiet || (old.mode == settings.mode && self.manual_pass.get());
        if old.mode != settings.mode {
            self.yielding.set(false);
        }
        self.manual_pass.set(pass);
        self.wake_up();
        unsafe {
            PostMessageW(self.hwnd, APPLY, pass as usize, 0);
        }
    }

    fn set_pass(&self, enabled: bool) {
        self.manual_pass.set(enabled);
        self.apply_style();
    }

    pub fn yield_input(&self, active: bool) {
        if self.yielding.replace(active) != active {
            unsafe {
                PostMessageW(self.hwnd, AUTO_STYLE, 0, 0);
            }
        }
    }

    pub fn effective_opacity(&self) -> u8 {
        if self.yielding.get() {
            self.settings.get().opacity.min(24)
        } else {
            self.settings.get().opacity
        }
    }

    fn apply_style(&self) {
        let enabled = self.manual_pass.get() || self.yielding.get();
        let opacity = self.effective_opacity();
        unsafe {
            let original = GetWindowLongW(self.hwnd, GWL_EXSTYLE) as u32;
            let interactive = original & !(WS_EX_LAYERED | WS_EX_TRANSPARENT);
            let mut style = interactive;
            if enabled || opacity < 100 {
                style |= WS_EX_LAYERED;
            }
            if enabled {
                style |= WS_EX_TRANSPARENT;
            }
            if original != style {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, style as i32);
            }
            if style & WS_EX_LAYERED != 0
                && SetLayeredWindowAttributes(
                    self.hwnd,
                    0,
                    (opacity as u16 * 255 / 100) as u8,
                    LWA_ALPHA,
                ) == 0
            {
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, interactive as i32);
                self.issue.set(Some("当前显示环境不支持透明合成"));
            }
        }
    }

    fn act(&self, action: Action) {
        let Some(tray) = &self.tray else {
            return;
        };
        self.cancel();
        self.wake_up();
        unsafe {
            match action {
                Action::Audio => {
                    let mut settings = self.settings.get();
                    settings.audio = !settings.audio;
                    self.settings.set(settings);
                }
                Action::Yarn => self.emit(Event::Yarn),
                Action::Turn => self.orbit.borrow_mut().turn(),
                Action::Preferences => self.emit(Event::Preferences),
                Action::Stroke => self.emit(Event::Stroke(Zone::Head)),
                Action::Sleep => self.emit(Event::Sleep),
                Action::Roll => self.emit(Event::Roll),
                Action::QuietFor(minutes) => {
                    let mut s = self.settings.get();
                    s.quiet_for(minutes, depet::config::unix_seconds());
                    self.configure(s);
                }
                Action::SetMode(mode) => {
                    if mode == Mode::Quiet && !tray.ready() {
                        return;
                    }
                    let mut settings = self.settings.get();
                    settings.select(mode);
                    self.settings.set(settings);
                    self.yielding.set(false);
                    self.set_pass(mode == Mode::Quiet);
                    self.transition(Visibility::reveal);
                }
                Action::ToggleVisibility if self.visible() => {
                    self.transition(Visibility::hide);
                }
                Action::TogglePass => {
                    self.restore_mode();
                    self.yielding.set(false);
                    self.set_pass(!self.manual_pass.get());
                    self.transition(Visibility::reveal);
                }
                Action::Exit => {
                    if let Some(tray) = &self.tray {
                        tray.remove();
                    }
                    PostMessageW(self.hwnd, WM_CLOSE, 0, 0);
                }
                Action::Restore | Action::Recall | Action::ToggleVisibility => {
                    self.restore_mode();
                    self.yielding.set(false);
                    self.set_pass(false);
                    if action == Action::Recall {
                        self.orbit.replace(Orbit::default());
                        self.emit(Event::Recall);
                    } else if action == Action::Restore {
                        self.emit(Event::Restore);
                    }
                    self.transition(Visibility::reveal);
                }
            }
        }
    }

    pub fn dragging(&self) -> bool {
        self.drag.get().is_some_and(|drag| drag.moving) && !self.orbit.borrow().grabbed()
    }

    fn zone(&self, at: [f32; 2]) -> Zone {
        self.presented
            .get()
            .map_or(Zone::Head, |(rig, yaw)| Model::touch_zone(&rig, yaw, at))
    }

    fn dpi_scale(&self) -> f32 {
        unsafe { GetDpiForWindow(self.hwnd).max(96) as f32 / 96. }
    }

    fn begin(&self, lparam: LPARAM, turn: bool) {
        self.cancel();
        self.pending.set(None);
        let mut rect = RECT::default();
        let mut press = POINT {
            x: lparam as i16 as i32,
            y: (lparam >> 16) as i16 as i32,
        };
        unsafe {
            if ClientToScreen(self.hwnd, &mut press) == 0
                || GetWindowRect(self.hwnd, &mut rect) == 0
            {
                return;
            }
            SetCapture(self.hwnd);
            if GetCapture() != self.hwnd {
                return;
            }
            self.drag.set(Some(Drag::new(
                [press.x, press.y],
                [rect.left, rect.top],
                rect.right - rect.left,
                self.dpi_scale(),
            )));
            self.wake_up();
            if turn && self.role == Role::Pet {
                self.orbit.borrow_mut().start_grab(press.x);
                self.last_click.set(None);
                self.rubbing.set(None);
            }
            self.trail
                .borrow_mut()
                .add(Instant::now(), [press.x, press.y]);
            // A background window cannot rely on capture outside its visible
            // region. Poll only while pressed to catch fast exits and releases.
            if SetTimer(self.hwnd, DRAG_TIMER, 15, None) == 0 {
                self.cancel();
            }
        }
    }

    fn cancel(&self) {
        if self.drag.take().is_some() {
            self.wake_up();
            self.orbit.borrow_mut().release();
            self.trail.replace(Trail::default());
            unsafe {
                KillTimer(self.hwnd, DRAG_TIMER);
                if GetCapture() == self.hwnd {
                    ReleaseCapture();
                }
            }
        }
    }

    fn update(&self, up: bool) {
        let Some(mut drag) = self.drag.get() else {
            return;
        };
        let mut point = POINT::default();
        unsafe {
            if GetCapture() != self.hwnd || GetCursorPos(&mut point) == 0 {
                self.cancel();
                return;
            }
            let button = if GetSystemMetrics(SM_SWAPBUTTON) == 0 {
                VK_LBUTTON
            } else {
                VK_RBUTTON
            };
            let released = up || GetAsyncKeyState(button as i32) >= 0;
            let cursor = [point.x, point.y];
            let started = drag.moving;
            if self.orbit.borrow().grabbed() {
                drag.target(cursor, drag.side);
                self.drag.set(Some(drag));
                if drag.moving {
                    if !started {
                        self.wake_up();
                    }
                    self.orbit.borrow_mut().drag(cursor[0], drag.side);
                } else if released {
                    self.orbit.replace(Orbit::default());
                }
                if released {
                    self.cancel();
                }
                return;
            }
            let now = Instant::now();
            self.trail.borrow_mut().add(now, cursor);
            // Use the monitor under the grab point even while the majority
            // of the window is still on another DPI. The grab is normalized
            // to its original size, so repeated crossings cannot drift.
            let side = if self.role == Role::Pet {
                Screen::for_pet(cursor, self.settings.get()).map_or(drag.side, Screen::side)
            } else {
                drag.side
            };
            let target = drag.target(cursor, side);
            if !started && drag.moving {
                self.wake_up();
            }
            self.drag.set(Some(drag));
            if released {
                let velocity = self.trail.borrow().velocity();
                self.cancel();
                if !drag.moving {
                    let double =
                        self.last_click
                            .replace(Some((now, cursor)))
                            .is_some_and(|(t, p)| {
                                now.duration_since(t).as_millis() < GetDoubleClickTime() as u128
                                    && p[0].abs_diff(cursor[0]) < 10
                                    && p[1].abs_diff(cursor[1]) < 10
                            });
                    if double {
                        self.last_click.set(None);
                    }
                    self.emit(if double {
                        Event::Jump
                    } else {
                        Event::Tap(self.zone(drag.offset))
                    });
                } else if let Some([x, y]) = target {
                    self.last_click.set(None);
                    self.emit(Event::Release {
                        cursor,
                        placement: Placement { x, y, side },
                        velocity,
                    });
                }
            }
            if let Some([x, y]) = target {
                let mut rect = RECT::default();
                if GetWindowRect(self.hwnd, &mut rect) == 0 {
                    self.cancel();
                    return;
                }
                let resize = rect.right - rect.left != side;
                if (rect.left, rect.top) != (x, y) || resize {
                    SetWindowPos(
                        self.hwnd,
                        std::ptr::null_mut(),
                        x,
                        y,
                        side,
                        side,
                        SWP_NOACTIVATE | SWP_NOZORDER | if resize { 0 } else { SWP_NOSIZE },
                    );
                }
            }
        }
    }

    fn handle(&self, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
        match msg {
            VISIBILITY => unsafe {
                let visible = self.visibility.get().visible();
                if !visible {
                    if let Some(shadow) = &self.shadow {
                        shadow.hide();
                    }
                    self.cancel();
                }
                ShowWindow(self.hwnd, if visible { SW_SHOWNOACTIVATE } else { SW_HIDE });
                self.wake_up();
            },
            OVERLAY if self.role == Role::Yarn => {
                if wp == 0 || lp != 0 {
                    self.cancel();
                }
                self.set_pass(lp != 0);
                unsafe {
                    ShowWindow(self.hwnd, if wp == 0 { SW_HIDE } else { SW_SHOWNOACTIVATE });
                }
            }
            AUTO_STYLE => self.apply_style(),
            APPLY => {
                if wp != 0 {
                    self.cancel();
                }
                self.set_pass(wp != 0);
                let z = z_order(self.settings.get().topmost);
                unsafe {
                    SetWindowPos(
                        self.hwnd,
                        z,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
            }
            WM_HOTKEY if wp == HOTKEY as usize => self.act(Action::Recall),
            SUMMON => self.act(Action::Recall),
            MOVE => {
                if let Some(p) = self.pending.take() {
                    self.place_now(p);
                }
            }
            // GPUI 0.3 otherwise returns MA_ACTIVATE, overriding WS_EX_NOACTIVATE.
            WM_MOUSEACTIVATE => return Some(MA_NOACTIVATE as LRESULT),
            // MK_SHIFT comes with this window's mouse message. No key hook.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.begin(lp, wp & 0x0004 != 0),
            WM_LBUTTONUP => self.update(true),
            WM_RBUTTONDOWN | WM_RBUTTONDBLCLK => self.cancel(),
            WM_RBUTTONUP | WM_CONTEXTMENU => {
                self.cancel();
                if self.role == Role::Yarn {
                    self.emit(Event::Yarn);
                } else if let Some(action) = self.tray.as_ref().and_then(Tray::popup) {
                    self.act(action);
                }
            }
            tray::CALLBACK => {
                if let Some(action) = self.tray.as_ref().and_then(|t| t.callback(lp)) {
                    self.act(action);
                }
            }
            _ if (self.tray.as_ref().is_some_and(|t| msg == t.taskbar_created) && msg != 0)
                || (msg == WM_TIMER && wp == tray::RETRY_TIMER) =>
            {
                if let Some(tray) = &self.tray
                    && !tray.register()
                {
                    self.act(Action::Restore);
                }
            }
            WM_TIMER if wp == DRAG_TIMER => self.update(false),
            WM_MOUSEMOVE if self.drag.get().is_some() => self.update(false),
            _ => {
                if (msg == WM_DESTROY || (msg == WM_SHOWWINDOW && wp == 0))
                    && let Some(shadow) = &self.shadow
                {
                    shadow.hide();
                }
                if self.role == Role::Pet {
                    match (msg, wp as u32) {
                        (WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK) => {
                            self.transition(|v| v.lock(true))
                        }
                        (WM_WTSSESSION_CHANGE, WTS_SESSION_UNLOCK) => {
                            self.transition(|v| v.lock(false))
                        }
                        (WM_POWERBROADCAST, PBT_APMSUSPEND) => self.transition(|v| v.suspend(true)),
                        (
                            WM_POWERBROADCAST,
                            PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND | PBT_APMRESUMECRITICAL,
                        ) => self.transition(|v| v.suspend(false)),
                        _ => {}
                    }
                }
                // Wake at the start of a hover, never for every raw mouse sample.
                // Three deliberate direction changes produce a purr.
                if msg == WM_MOUSEMOVE
                    && self.role == Role::Pet
                    && let Some([x, _]) = crate::screen::cursor()
                {
                    let now = Instant::now();
                    if self
                        .last_hover
                        .replace(Some(now))
                        .is_none_or(|t| now.duration_since(t) >= Duration::from_millis(140))
                    {
                        self.wake_up();
                    }
                    let (at, anchor, sign, n) = self.rubbing.get().unwrap_or((now, x, 0, 0));
                    if now.duration_since(at).as_millis() > 750 || self.rubbing.get().is_none() {
                        self.rubbing.set(Some((now, x, 0, 0)));
                    } else if (x - anchor).unsigned_abs() as f32 > 14. * self.dpi_scale() {
                        let dir = (x - anchor).signum();
                        let changes = n + u8::from(sign != 0 && sign != dir);
                        if changes >= 3 {
                            let at = self.position().map_or([0.5; 2], |p| {
                                [lp as i16 as f32, (lp >> 16) as i16 as f32]
                                    .map(|v| v / p.side.max(1) as f32)
                            });
                            self.emit(Event::Stroke(self.zone(at)));
                            self.rubbing.set(None);
                        } else {
                            self.rubbing.set(Some((now, x, dir, changes)));
                        }
                    }
                } else if msg == windows_sys::Win32::UI::Controls::WM_MOUSELEAVE {
                    self.rubbing.set(None);
                    self.last_hover.set(None);
                }
                if msg == WM_DESTROY && self.hotkey.replace(false) {
                    unsafe {
                        UnregisterHotKey(self.hwnd, HOTKEY);
                    }
                }
                if msg == WM_DESTROY
                    && let Some(tray) = &self.tray
                {
                    tray.remove();
                }
                if matches!(msg, WM_CANCELMODE | WM_CAPTURECHANGED | WM_DESTROY)
                    || (msg == WM_SHOWWINDOW && wp == 0)
                    || (msg == WM_WTSSESSION_CHANGE && wp == WTS_SESSION_LOCK as usize)
                    || (msg == WM_POWERBROADCAST && wp == PBT_APMSUSPEND as usize)
                {
                    self.cancel();
                }
                return None;
            }
        }
        Some(0)
    }
}

unsafe extern "system" fn subclass(
    hwnd: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    // Keep the state alive across re-entrant calls, including window destruction.
    let ptr = data as *const Native;
    unsafe {
        Rc::increment_strong_count(ptr);
        let state = Rc::from_raw(ptr);
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(subclass), id);
            WTSUnRegisterSessionNotification(hwnd);
            drop(Rc::from_raw(ptr));
        }
        state
            .handle(msg, wp, lp)
            .unwrap_or_else(|| DefSubclassProc(hwnd, msg, wp, lp))
    }
}
