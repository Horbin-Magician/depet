//! GPUI preferences. All edits use the same settings as the tray commands.
use crate::{
    graphics::{Graphics, Sprite},
    native::{Event, Native},
    startup,
};
use depet::config::{Appearance, Mode, Power, Settings};
use depet::timer::{Command, Kind, Status};
use std::time::Instant;
mod appearance;
mod timers;
use gpui::{prelude::*, *};
use std::rc::Rc;
use std::sync::Arc;

#[cfg(target_os = "macos")]
actions!(depet, [ClosePreferences, QuitDePet]);

#[cfg(target_os = "macos")]
pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-w", ClosePreferences, None),
        KeyBinding::new("escape", ClosePreferences, None),
        KeyBinding::new("cmd-q", QuitDePet, None),
    ]);
    // A click can leave no focused child. Keep window commands available
    // without adding a keyboard monitor to the desktop panel.
    cx.on_action(|_: &ClosePreferences, cx| {
        if let Some(handle) = cx.active_window().and_then(|h| h.downcast::<Preferences>()) {
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            });
        }
    });
    cx.on_action(|_: &QuitDePet, cx| cx.quit());
}

const UI_FONT: &str = if cfg!(target_os = "macos") {
    "PingFang SC"
} else {
    "Microsoft YaHei UI"
};
const LATIN_FONT: &str = if cfg!(target_os = "macos") {
    ".SystemUIFont"
} else {
    "Segoe UI"
};
const BG: u32 = 0x191920;
const PANEL: u32 = 0x24242e;
const INSET: u32 = 0x31313e;
const TEXT: u32 = 0xf9f6ed;
const SUB: u32 = 0xb1b1c4;
const GOLD: u32 = 0xffc458;

#[derive(Clone, Copy, PartialEq)]
enum Page {
    General,
    Appearance,
    Interaction,
    Desktop,
    Companion,
    Timers,
    System,
    Territory,
    Night,
}

#[derive(Clone, Copy)]
enum Edit {
    PickTimer(Kind),
    StartTimer(Command),
    Minutes(Kind, i16),
    Interval(usize, i16),
    Reminder(usize),
    Page(Page),
    Appearance(Appearance),
    Mode(Mode),
    Zoom(i32),
    Opacity(i32),
    Activity(u8),
    Nap(i32),
    Volume(i32),
    Top,
    Audio,
    Fullscreen,
    Power(Power),
    Explore,
    Visit,
    Roam,
    Avoid,
    QuietFor(u8),
    Range([u8; 2]),
    Exclude,
    Boundary(usize, i8),
    Remember,
    Forget,
    DailyHello,
    Rhythm,
    MuteNight,
    Hour(usize, i8),
    Shortcut,
    Startup,
    Summon,
    Turn,
    ResetView,
    Close,
}

pub struct Preferences {
    graphics: Graphics,
    angle: Option<f32>,
    previews: [appearance::Preview; Appearance::ALL.len()],
    native: Rc<Native>,
    focus: FocusHandle,
    page: Page,
    startup: Option<bool>,
    last: Settings,
    quiet_minutes: u64,
    confirm_forget: bool,
    status: Status,
    timer_kind: Kind,
    message: Option<&'static str>,
}

impl Preferences {
    pub fn new(
        native: Rc<Native>,
        graphics: Graphics,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let last = native.settings.get();
        let status = native.planner.borrow().status(Instant::now());
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            previews: Default::default(),
            graphics,
            angle: None,
            native,
            focus,
            page: Page::General,
            startup: startup::enabled().ok(),
            last,
            quiet_minutes: 0,
            confirm_forget: false,
            status,
            timer_kind: status
                .running
                .map(|r| r.kind)
                .or_else(|| status.completed.and_then(Kind::next))
                .or(status.completed)
                .unwrap_or(Kind::Focus),
            message: None,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let mut s = self.native.settings.get();
        s.location = None;
        s.memory.seconds /= 60;
        let left = Self::quiet_minutes(s);
        let status = self.native.planner.borrow().status(Instant::now());
        if status.completed != self.status.completed
            && let Some(kind) = status.completed.and_then(Kind::next)
        {
            self.timer_kind = kind;
        }
        let time_changed = self.page == Page::Timers && self.status != status;
        self.status = status;
        if self.last != s
            || time_changed
            || self.quiet_minutes != left
            || self.message != self.native.issue.get()
            || self.angle != Some(self.native.orbit.borrow().angle())
        {
            self.last = s;
            self.quiet_minutes = left;
            self.message = self.native.issue.get();
            cx.notify();
        }
    }

    fn quiet_minutes(s: Settings) -> u64 {
        s.quiet_until
            .saturating_sub(depet::config::unix_seconds())
            .div_ceil(60)
    }

    fn edit(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        let mut s = self.native.settings.get();
        if !matches!(edit, Edit::Forget) {
            self.confirm_forget = false;
        }
        match edit {
            Edit::PickTimer(kind) => {
                if self.status.running.is_none() {
                    self.timer_kind = kind;
                }
                cx.notify();
                return;
            }
            Edit::StartTimer(command) => {
                let now = Instant::now();
                let mut planner = self.native.planner.borrow_mut();
                planner.command(command, now, s.timers);
                self.status = planner.status(now);
                self.native.wake_up();
                cx.notify();
                return;
            }
            Edit::Minutes(kind, delta) => {
                let item = match kind {
                    Kind::Focus => &mut s.timers.focus,
                    Kind::Break => &mut s.timers.rest,
                    Kind::Countdown => &mut s.timers.countdown,
                };
                *item = item.saturating_add_signed(delta);
            }
            Edit::Interval(i, delta) => {
                let item = &mut s.timers.intervals[i];
                *item = item.saturating_add_signed(delta).clamp(1, 240);
            }
            Edit::Reminder(i) => {
                let item = &mut s.timers.intervals[i];
                *item = if *item == 0 { [30, 45, 20][i] } else { 0 };
            }
            Edit::Remember => s.remember = !s.remember,
            Edit::Forget if !self.confirm_forget => {
                self.confirm_forget = true;
                cx.notify();
                return;
            }
            Edit::Forget => {
                s.remember = false;
                s.memory = Default::default();
                self.confirm_forget = false;
            }
            Edit::DailyHello => s.daily_hello = !s.daily_hello,
            Edit::Rhythm => s.rhythm = !s.rhythm,
            Edit::MuteNight => s.mute_night = !s.mute_night,
            Edit::Hour(i, step) => {
                let shift = |h: u8| (h as i8 + step).rem_euclid(24) as u8;
                let h = shift(s.night_hours[i]);
                s.night_hours[i] = if h == s.night_hours[1 - i] {
                    shift(h)
                } else {
                    h
                };
            }
            Edit::Page(index) => {
                self.page = index;
                cx.notify();
                return;
            }
            Edit::Close => {
                window.remove_window();
                return;
            }
            Edit::Summon => {
                self.native.summon();
                return;
            }
            Edit::Turn => {
                self.native.orbit.borrow_mut().turn();
                self.native.wake_up();
                return;
            }
            Edit::ResetView => {
                self.native.orbit.replace(Default::default());
                self.native.wake_up();
                return;
            }
            Edit::Appearance(look) => s.appearance = look,
            Edit::Mode(mode) => s.select(mode),
            Edit::Zoom(step) => s.zoom = (s.zoom as i32 + step).clamp(50, 300) as u16,
            Edit::Opacity(step) => s.opacity = (s.opacity as i32 + step).clamp(30, 100) as u8,
            Edit::Volume(step) => s.volume = (s.volume as i32 + step).clamp(0, 100) as u8,
            Edit::Activity(n) => s.activity = n,
            Edit::Nap(step) => s.sleep_minutes = (s.sleep_minutes as i32 + step).clamp(1, 30) as u8,
            Edit::Top => s.topmost = !s.topmost,
            Edit::Audio => s.audio = !s.audio,
            Edit::Fullscreen => s.hide_fullscreen = !s.hide_fullscreen,
            Edit::Power(power) => s.power = power,
            Edit::Explore => {
                s.explore_windows = !s.explore_windows;
                if s.explore_windows && s.mode == Mode::Free {
                    self.native.emit(Event::Explore);
                }
            }
            Edit::Visit => {
                self.native.emit(Event::Explore);
            }
            Edit::Roam => s.cross_screen = !s.cross_screen,
            Edit::Avoid => s.smart_avoid = !s.smart_avoid,
            Edit::QuietFor(0) => s.restore(),
            Edit::QuietFor(minutes) => s.quiet_for(minutes, depet::config::unix_seconds()),
            Edit::Range(range) => {
                s.activity_range = range;
                s.exclude = false;
            }
            Edit::Exclude => s.exclude = !s.exclude,
            Edit::Boundary(i, step) => {
                let pair = if i < 2 {
                    &mut s.activity_range
                } else {
                    &mut s.forbidden
                };
                if i % 2 == 0 {
                    pair[0] = pair[0].saturating_add_signed(step).min(pair[1] - 10);
                } else {
                    pair[1] = pair[1].saturating_add_signed(step).clamp(pair[0] + 10, 100);
                }
            }
            Edit::Shortcut => s.shortcut = !s.shortcut,
            Edit::Startup => {
                #[cfg(target_os = "macos")]
                if self.startup.is_none() {
                    startup::open_settings();
                    return;
                }
                if let Some(old) = self.startup {
                    if startup::set(!old).is_ok() {
                        self.startup = Some(!old);
                        self.native.issue.set(None);
                    } else {
                        self.native.issue.set(Some("无法更新登录启动项"));
                    }
                }
                cx.notify();
                return;
            }
        }
        if s.has_room() {
            self.native.configure(s);
        } else {
            self.native
                .issue
                .set(Some("请至少保留一段 10% 宽的活动空间"));
        }
        cx.notify();
    }

    fn button(
        cx: &mut Context<Self>,
        id: usize,
        label: impl Into<SharedString>,
        action: Edit,
        on: bool,
    ) -> Stateful<Div> {
        let label = label.into();
        let accessible = match action {
            Edit::Minutes(_, -1) => "缩短定时",
            Edit::Minutes(_, _) => "延长定时",
            Edit::Interval(_, -5) => "缩短提醒间隔",
            Edit::Interval(_, _) => "延长提醒间隔",
            Edit::Hour(0, -1) => "提前夜间开始时间",
            Edit::Hour(0, _) => "推迟夜间开始时间",
            Edit::Hour(_, -1) => "提前夜间结束时间",
            Edit::Hour(_, _) => "推迟夜间结束时间",
            Edit::Boundary(i, step) => match (i, step < 0) {
                (0, true) => "左移活动区起点",
                (0, false) => "右移活动区起点",
                (1, true) => "左移活动区终点",
                (1, false) => "右移活动区终点",
                (2, true) => "左移禁入带起点",
                (2, false) => "右移禁入带起点",
                (_, true) => "左移禁入带终点",
                (_, false) => "右移禁入带终点",
            },
            Edit::Zoom(n) => {
                if n < 0 {
                    "缩小桌宠"
                } else {
                    "放大桌宠"
                }
            }
            Edit::Opacity(n) => {
                if n < 0 {
                    "降低不透明度"
                } else {
                    "提高不透明度"
                }
            }
            Edit::Nap(n) => {
                if n < 0 {
                    "提前自动休息"
                } else {
                    "延后自动休息"
                }
            }
            Edit::Volume(n) => {
                if n < 0 {
                    "调低音量"
                } else {
                    "调高音量"
                }
            }
            _ => label.as_ref(),
        }
        .to_owned();
        div()
            .id(("button", id))
            .role(Role::Button)
            .aria_label(accessible)
            .tab_index(if id == 50 { 0 } else { id as isize + 1 })
            .border_1()
            .border_color(rgba(0))
            .focus_visible(|d| d.border_color(rgb(TEXT)))
            .when(
                matches!(
                    action,
                    Edit::Mode(_) | Edit::Activity(_) | Edit::Range(_) | Edit::PickTimer(_)
                ),
                |d| d.aria_toggled(if on { Toggled::True } else { Toggled::False }),
            )
            .flex()
            .items_center()
            .justify_center()
            .h(px(32.))
            .px(px(13.))
            .rounded(px(9.))
            .cursor_pointer()
            .text_size(px(13.))
            .font_weight(FontWeight::SEMIBOLD)
            .bg(rgb(if on { GOLD } else { INSET }))
            .text_color(rgb(if on { BG } else { TEXT }))
            .hover(move |d| d.bg(rgb(if on { 0xffd581 } else { 0x454555 })))
            .child(label)
            .on_click(cx.listener(move |this, _, w, cx| this.edit(action, w, cx)))
    }

    fn toggle(
        cx: &mut Context<Self>,
        id: usize,
        on: bool,
        action: Edit,
        label: &'static str,
    ) -> AnyElement {
        div()
            .id(("toggle", id))
            .role(Role::Switch)
            .aria_label(label)
            .aria_toggled(if on { Toggled::True } else { Toggled::False })
            .tab_index(id as isize + 1)
            .border_1()
            .border_color(rgba(0))
            .focus_visible(|d| d.border_color(rgb(TEXT)))
            .cursor_pointer()
            .rounded_full()
            .w(px(43.))
            .h(px(24.))
            .flex()
            .items_center()
            .p(px(2.))
            .when(on, |d| d.justify_end())
            .bg(rgb(if on { GOLD } else { 0x525264 }))
            .child(
                div()
                    .size(px(18.))
                    .rounded_full()
                    .bg(rgb(if on { BG } else { TEXT })),
            )
            .on_click(cx.listener(move |this, _, w, cx| this.edit(action, w, cx)))
            .into_any_element()
    }

    fn stepper(
        cx: &mut Context<Self>,
        id: usize,
        value: String,
        minus: Edit,
        plus: Edit,
    ) -> AnyElement {
        div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Self::button(cx, id, "−", minus, false)
                    .px_0()
                    .w(px(32.))
                    .text_size(px(19.)),
            )
            .child(
                div()
                    .w(px(68.))
                    .text_center()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(value),
            )
            .child(
                Self::button(cx, id + 1, "+", plus, false)
                    .px_0()
                    .w(px(32.))
                    .text_size(px(18.)),
            )
            .into_any_element()
    }

    fn row(title: &'static str, hint: &'static str, control: AnyElement) -> Div {
        div()
            .w_full()
            .flex()
            .items_center()
            .justify_between()
            .min_h(px(63.))
            .gap(px(8.))
            .px(px(18.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_size(px(12.)).text_color(rgb(SUB)).child(hint)),
            )
            .child(control)
    }

    fn group(rows: Vec<Div>) -> Div {
        let row_height = match rows.len() {
            0..=4 => 63.,
            5 => 54.,
            _ => 51.,
        };
        let mut panel = div()
            .flex()
            .flex_col()
            .bg(rgb(PANEL))
            .rounded(px(16.))
            .py(px(3.));
        for (i, row) in rows.into_iter().enumerate() {
            if i > 0 {
                panel = panel.child(div().mx(px(18.)).h(px(1.)).bg(rgb(INSET)));
            }
            panel = panel.child(row.min_h(px(row_height)));
        }
        panel
    }

    fn general(s: Settings, cx: &mut Context<Self>) -> Div {
        Self::group(vec![
            Self::row(
                "桌宠大小",
                "100% 为默认大小",
                Self::stepper(
                    cx,
                    20,
                    format!("{}%", s.zoom),
                    Edit::Zoom(-25),
                    Edit::Zoom(25),
                ),
            ),
            Self::row(
                "不透明度",
                "最低保留 30% 可见度",
                Self::stepper(
                    cx,
                    22,
                    format!("{}%", s.opacity),
                    Edit::Opacity(-10),
                    Edit::Opacity(10),
                ),
            ),
            Self::row(
                "始终置顶",
                "让桌宠显示在其他窗口上方",
                Self::toggle(cx, 24, s.topmost, Edit::Top, "始终置顶"),
            ),
            Self::view_controls(cx),
        ])
    }

    fn view_controls(cx: &mut Context<Self>) -> Div {
        Self::row(
            "3D 视角",
            "按住 Shift 左右拖动桌宠旋转",
            div()
                .flex()
                .gap(px(6.))
                .child(Self::button(cx, 25, "回正", Edit::ResetView, false).px(px(12.)))
                .child(Self::button(cx, 26, "转一圈", Edit::Turn, false).px(px(12.)))
                .into_any_element(),
        )
    }

    fn interaction(s: Settings, cx: &mut Context<Self>) -> Div {
        let mut options = div().flex().gap(px(4.));
        for (i, caption) in ["安静", "适中", "活泼"].into_iter().enumerate() {
            let n = (i + 1) as u8;
            options = options.child(
                Self::button(cx, 30 + i, caption, Edit::Activity(n), s.activity == n).px(px(10.)),
            );
        }
        Self::group(vec![
            Self::row("活跃度", "调整自由散步的频率", options.into_any_element()),
            Self::row(
                "自动休息",
                "自由与陪伴模式下的安静时长",
                Self::stepper(
                    cx,
                    33,
                    format!("{} 分钟", s.sleep_minutes),
                    Edit::Nap(-1),
                    Edit::Nap(1),
                ),
            ),
            Self::row(
                "互动音效",
                match s.appearance {
                    Appearance::Midnight => "单击喵叫，来回抚摸会呼噜",
                    Appearance::Westie => "右键「狗狗动作」可体验八种声音",
                },
                Self::toggle(cx, 35, s.audio, Edit::Audio, "互动音效"),
            ),
            Self::row(
                "音量",
                "只调整 DePet 的声音",
                Self::stepper(
                    cx,
                    36,
                    format!("{}%", s.volume),
                    Edit::Volume(-10),
                    Edit::Volume(10),
                ),
            ),
        ])
    }

    fn desktop(s: Settings, cx: &mut Context<Self>) -> Div {
        let mut explore = div().flex().items_center().gap(px(10.));
        if s.mode == Mode::Free && s.explore_windows {
            explore = explore.child(Self::button(cx, 61, "换个落点", Edit::Visit, false));
        }
        let mut times = div().flex().items_center().gap(px(4.));
        if s.mode == Mode::Quiet {
            times = times.child(Self::button(cx, 64, "恢复", Edit::QuietFor(0), false));
        } else {
            for (i, m) in [15, 30, 60].into_iter().enumerate() {
                times = times.child(
                    Self::button(cx, 64 + i, format!("{m}"), Edit::QuietFor(m), false).px(px(10.)),
                );
            }
        }
        let mut rows = vec![
            Self::row(
                "窗口探索",
                "自由模式下跳上窗口边缘",
                explore
                    .child(Self::toggle(
                        cx,
                        60,
                        s.explore_windows,
                        Edit::Explore,
                        "窗口探索",
                    ))
                    .into_any_element(),
            ),
            Self::row(
                "跨屏移动",
                if s.restricted() {
                    "自定义活动区域期间暂停"
                } else {
                    "自由散步或跟随鼠标前往邻屏"
                },
                Self::toggle(cx, 62, s.cross_screen, Edit::Roam, "跨屏移动"),
            ),
            Self::row(
                "智能避让",
                "鼠标快速靠近时暂时淡出并穿透",
                Self::toggle(cx, 63, s.smart_avoid, Edit::Avoid, "智能避让"),
            ),
            Self::row(
                "定时勿扰",
                "选择分钟数，到时恢复原模式",
                times.into_any_element(),
            ),
        ];
        rows.push(Self::row(
            "活动区域",
            "限制左右边界，设置禁入带",
            Self::button(
                cx,
                67,
                if s.restricted() {
                    "编辑区域"
                } else {
                    "全屏宽度"
                },
                Edit::Page(Page::Territory),
                false,
            )
            .into_any_element(),
        ));
        Self::group(rows)
    }

    fn territory(s: Settings, cx: &mut Context<Self>) -> Div {
        let mut options = div().flex().items_center().gap(px(4.));
        for (i, (label, range)) in [("左半", [0, 50]), ("全宽", [0, 100]), ("右半", [50, 100])]
            .into_iter()
            .enumerate()
        {
            options = options.child(
                Self::button(
                    cx,
                    70 + i,
                    label,
                    Edit::Range(range),
                    s.activity_range == range && !s.exclude,
                )
                .px(px(9.)),
            );
        }
        let mut bar = div()
            .flex()
            .w_full()
            .h(px(12.))
            .overflow_hidden()
            .rounded_full();
        for i in 0..100 {
            let in_band = |[a, b]: [u8; 2]| (a..b).contains(&i);
            let color = if !in_band(s.activity_range) {
                INSET
            } else if s.exclude && in_band(s.forbidden) {
                0xe68078
            } else if s.lanes().iter().any(|r| r[1] - r[0] >= 10 && in_band(*r)) {
                GOLD
            } else {
                INSET
            };
            bar = bar.child(div().flex_1().h_full().bg(rgb(color)));
        }
        let mut rows = vec![Self::row(
            "活动范围",
            "按屏幕宽度计算",
            options.into_any_element(),
        )];
        for (i, (title, hint, value)) in [
            ("活动区左边界", "金色为可活动的区域", s.activity_range[0]),
            ("活动区右边界", "每次调整 5%", s.activity_range[1]),
            ("禁入带左边界", "红色区域内禁止活动", s.forbidden[0]),
            ("禁入带右边界", "拖动桌宠可以换到另一侧", s.forbidden[1]),
        ]
        .into_iter()
        .enumerate()
        {
            if i == 2 {
                rows.push(Self::row(
                    "禁入带",
                    "保留至少一段 10% 的空间",
                    Self::toggle(cx, 77, s.exclude, Edit::Exclude, "禁入带"),
                ));
                if !s.exclude {
                    break;
                }
            }
            rows.push(Self::row(
                title,
                hint,
                Self::stepper(
                    cx,
                    if i < 2 { 73 + i * 2 } else { 78 + (i - 2) * 2 },
                    format!("{value}%"),
                    Edit::Boundary(i, -5),
                    Edit::Boundary(i, 5),
                ),
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("活动区域"))
                    .child(Self::button(
                        cx,
                        69,
                        "返回桌面设置",
                        Edit::Page(Page::Desktop),
                        false,
                    )),
            )
            .child(bar)
            .child(Self::group(rows))
    }

    fn companion(&self, s: Settings, cx: &mut Context<Self>) -> Div {
        let m = s.memory;
        let hours = m.seconds / 3600;
        let minutes = m.seconds / 60 % 60;
        let title = if m.met == 0 {
            format!("与 {} 的第一天", s.appearance.label())
        } else {
            format!("相伴 {} 天    ·    {} 小时 {} 分钟", m.days, hours, minutes)
        };
        let detail = if !s.remember {
            "已暂停记忆。重新开启后继续累计。".to_owned()
        } else if m.met == 0 {
            "桌宠恢复活动后开始累计陪伴时间。".to_owned()
        } else {
            let habit = match m.favorite_period() {
                Some(0) => "习惯在凌晨和你玩",
                Some(1) => "习惯在上午和你玩",
                Some(2) => "习惯在下午和你玩",
                Some(_) => "习惯在晚上和你玩",
                None if m.likes_play() => "最近喜欢追毛线球",
                None if m.pets >= 4 => "最近喜欢被轻轻抚摸",
                None => "正在熟悉你的作息",
            };
            format!(
                "相识于 {}.{:02}.{:02}    ·    {habit}",
                m.met / 10000,
                m.met / 100 % 100,
                m.met % 100
            )
        };
        let mut rows = vec![
            Self::row(
                "本地记忆",
                "只在本机保存时长和互动统计",
                Self::toggle(cx, 90, s.remember, Edit::Remember, "本地记忆"),
            ),
            Self::row(
                "每日问候",
                "开启记忆后，每天第一次见面打招呼",
                Self::toggle(cx, 91, s.daily_hello, Edit::DailyHello, "每日问候"),
            ),
            Self::row(
                "跟随作息",
                "午间、夜间减少活动，夜间更早入睡",
                Self::toggle(cx, 92, s.rhythm, Edit::Rhythm, "跟随作息"),
            ),
            Self::row(
                "夜间静音",
                "夜间时段内自动关闭互动音效",
                Self::toggle(cx, 93, s.mute_night, Edit::MuteNight, "夜间静音"),
            ),
            Self::row(
                "夜间时段",
                "按系统本地时间计算",
                Self::button(
                    cx,
                    94,
                    format!("{:02}:00 – {:02}:00", s.night_hours[0], s.night_hours[1]),
                    Edit::Page(Page::Night),
                    false,
                )
                .into_any_element(),
            ),
        ];
        if m.met != 0 {
            rows.push(Self::row(
                "清除记忆",
                if self.confirm_forget {
                    "再次点击将清除统计并暂停记忆"
                } else {
                    "保留所有桌宠设置"
                },
                Self::button(
                    cx,
                    95,
                    if self.confirm_forget {
                        "确认清除"
                    } else {
                        "清除…"
                    },
                    Edit::Forget,
                    false,
                )
                .into_any_element(),
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .px(px(4.))
                    .flex()
                    .flex_col()
                    .gap(px(3.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(16.))
                            .child(title),
                    )
                    .child(div().text_color(rgb(SUB)).text_size(px(12.)).child(detail)),
            )
            .child(Self::group(rows))
    }

    fn night(s: Settings, cx: &mut Context<Self>) -> Div {
        let step = |cx: &mut Context<Self>, i| {
            Self::stepper(
                cx,
                96 + i * 2,
                format!("{:02}:00", s.night_hours[i]),
                Edit::Hour(i, -1),
                Edit::Hour(i, 1),
            )
        };
        div()
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("夜间时段"))
                    .child(Self::button(
                        cx,
                        89,
                        "返回陪伴设置",
                        Edit::Page(Page::Companion),
                        false,
                    )),
            )
            .child(Self::group(vec![
                Self::row("开始时间", "按整点调整", step(cx, 0)),
                Self::row("结束时间", "结束时间较早时跨越午夜", step(cx, 1)),
            ]))
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgb(SUB))
                    .child("跟随作息和夜间静音使用同一时段，两个功能可分别开启。"),
            )
    }

    fn system(&self, s: Settings, cx: &mut Context<Self>) -> Div {
        let mut power = div().flex().items_center().gap(px(5.));
        for (i, (mode, name)) in [
            (Power::Auto, "自动"),
            (Power::Smooth, "流畅"),
            (Power::Eco, "节能"),
        ]
        .into_iter()
        .enumerate()
        {
            power = power.child(Self::button(
                cx,
                130 + i,
                name,
                Edit::Power(mode),
                mode == s.power,
            ));
        }
        let startup = if let Some(on) = self.startup {
            Self::toggle(cx, 41, on, Edit::Startup, "开机启动")
        } else {
            #[cfg(target_os = "macos")]
            {
                Self::button(cx, 41, "登录项…", Edit::Startup, false).into_any_element()
            }
            #[cfg(windows)]
            div()
                .text_color(rgb(SUB))
                .child("启动项不可用")
                .into_any_element()
        };
        Self::group(vec![
            Self::row(
                "全屏时隐藏",
                "退出全屏后自动回到桌面",
                Self::toggle(cx, 40, s.hide_fullscreen, Edit::Fullscreen, "全屏时隐藏"),
            ),
            #[cfg(windows)]
            Self::row("开机启动", "登录 Windows 后启动当前程序", startup),
            #[cfg(target_os = "macos")]
            Self::row("开机启动", startup::hint(), startup),
            Self::row(
                "全局召回快捷键",
                if cfg!(target_os = "macos") {
                    "Control + Option + Shift + D"
                } else {
                    "Ctrl + Alt + Shift + D"
                },
                Self::toggle(cx, 42, s.shortcut, Edit::Shortcut, "全局召回快捷键"),
            ),
            Self::row(
                "帧率策略",
                match (s.power, self.graphics.is_software()) {
                    (Power::Auto, true) => "软件渲染中，已自动节能",
                    (Power::Auto, false) => "电池供电或系统节电时节能",
                    (Power::Smooth, true) => "软件渲染中，使用完整采样",
                    (Power::Eco, true) => "软件渲染中，静坐每秒 5 帧",
                    (Power::Smooth, false) => "运动时最高 60 帧每秒",
                    (Power::Eco, false) => "运动时最高 30 帧每秒",
                },
                power.into_any_element(),
            ),
        ])
    }
}

impl Preferences {
    fn titlebar(&self, appearance: Appearance, cx: &mut Context<Self>) -> Div {
        let drag = div()
            .id("preferences-title")
            .window_control_area(WindowControlArea::Drag)
            .flex()
            .flex_1()
            .h_full()
            .items_center()
            .pl(px(16.))
            .gap(px(10.))
            .child(self.previews[appearance as usize].view(64.))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(px(17.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("偏好设置"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .text_size(px(12.))
                            .text_color(rgb(SUB))
                            .child(
                                div()
                                    .font_family(LATIN_FONT)
                                    .text_color(rgb(GOLD))
                                    .child("DePet"),
                            )
                            .child(format!("·  {}", appearance.label())),
                    ),
            );
        // Windows uses the drag hitbox directly. AppKit needs the mouse event.
        #[cfg(target_os = "macos")]
        let drag = drag.on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move());

        let control = |id, label, glyph, hover| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .tab_index(0)
                .size(px(32.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(9.))
                .border_1()
                .border_color(rgba(0))
                .focus_visible(|d| d.border_color(rgb(TEXT)))
                .cursor_pointer()
                .font_family(LATIN_FONT)
                .text_size(px(20.))
                .text_color(rgb(SUB))
                .hover(move |d| d.bg(rgb(hover)).text_color(rgb(TEXT)))
                .child(glyph)
        };
        div()
            .flex()
            .items_center()
            .h(px(84.))
            .flex_shrink_0()
            .pr(px(16.))
            .child(drag)
            .child(Self::button(cx, 50, "召回桌宠", Edit::Summon, false).bg(rgb(PANEL)))
            .child(div().mx(px(12.)).w(px(1.)).h(px(18.)).bg(rgb(INSET)))
            .child(
                control("minimize", "最小化", "−", INSET)
                    .on_click(|_, window, _| window.minimize_window()),
            )
            .child(
                control("close", "关闭偏好设置", "×", 0xb93e50)
                    .on_click(|_, window, _| window.remove_window()),
            )
    }
}

impl Render for Preferences {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.native.settings.get();
        let mut tabs = div()
            .flex()
            .flex_shrink_0()
            .mx(px(23.))
            .gap(px(5.))
            .bg(rgb(PANEL))
            .rounded(px(12.))
            .p(px(4.));
        let selected = match self.page {
            Page::Territory => Page::Desktop,
            Page::Night => Page::Companion,
            page => page,
        };
        for (page, name) in [
            (Page::General, "常规"),
            (Page::Appearance, "外观"),
            (Page::Interaction, "互动"),
            (Page::Desktop, "桌面"),
            (Page::Companion, "陪伴"),
            (Page::Timers, "计时"),
            (Page::System, "系统"),
        ] {
            tabs = tabs.child(
                Self::button(cx, page as usize, name, Edit::Page(page), false)
                    .px_0()
                    .role(Role::Tab)
                    .aria_selected(selected == page)
                    .flex_1()
                    .bg(rgb(if selected == page { 0x414151 } else { PANEL }))
                    .text_color(rgb(if selected == page { TEXT } else { SUB })),
            );
        }
        let mut modes = div().flex().gap(px(7.));
        for (i, mode) in Mode::ALL.into_iter().enumerate() {
            modes = modes.child(
                Self::button(cx, 10 + i, mode.label(), Edit::Mode(mode), mode == s.mode).flex_1(),
            );
        }
        let hint = match s.mode {
            Mode::Free if s.explore_windows => "沿桌面散步，偶尔跳上窗口休息。",
            Mode::Free => "沿桌面底边自由散步，累了就趴下休息。",
            Mode::Follow => "沿底边追随鼠标，拖动后暂停跟随 3 秒。",
            Mode::Stay => "留在你放下的位置，安静陪伴。",
            Mode::Quiet if s.quiet_until > 0 => "定时勿扰中，到时将自动恢复之前的模式。",
            Mode::Quiet if cfg!(target_os = "macos") => {
                "趴睡、静音并穿透鼠标。在菜单栏选择「恢复交互」。"
            }
            Mode::Quiet => "趴睡、静音并穿透鼠标。单击托盘猫脸即可恢复。",
        };
        let hint = if s.mode == Mode::Quiet && s.quiet_until > 0 {
            format!(
                "勿扰还剩约 {} 分钟，到时恢复{}模式。",
                Self::quiet_minutes(s),
                s.previous_mode.label()
            )
        } else {
            hint.to_owned()
        };
        self.update_previews(s.appearance, window);
        let controls = match self.page {
            Page::General => Self::general(s, cx),
            Page::Appearance => self.appearance(s.appearance, cx),
            Page::Interaction => Self::interaction(s, cx),
            Page::Desktop => Self::desktop(s, cx),
            Page::Companion => self.companion(s, cx),
            Page::Timers => self.timers(s, cx),
            Page::System => self.system(s, cx),
            Page::Territory => Self::territory(s, cx),
            Page::Night => Self::night(s, cx),
        };
        let issue = self.native.issue.get();
        div()
            .id("preferences")
            .track_focus(&self.focus)
            .tab_group()
            .tab_stop(false)
            .role(Role::Dialog)
            .aria_label("DePet 偏好设置")
            .on_key_down(cx.listener(|_, key: &KeyDownEvent, window, cx| {
                match key.keystroke.key.as_str() {
                    "escape" => window.remove_window(),
                    "tab" if key.keystroke.modifiers.shift => window.focus_prev(cx),
                    "tab" => window.focus_next(cx),
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .text_size(px(14.))
            .font_family(UI_FONT)
            .flex()
            .flex_col()
            .child(self.titlebar(s.appearance, cx))
            .child(tabs)
            .child(
                div()
                    .id(("content", self.page as usize))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .px(px(23.))
                            .pt(px(14.))
                            .pb(px(12.))
                            .gap(px(14.))
                            .when(
                                matches!(
                                    self.page,
                                    Page::General
                                        | Page::Interaction
                                        | Page::Desktop
                                        | Page::System
                                ),
                                |d| {
                                    d.child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(9.))
                                            .pt(px(4.))
                                            .child(
                                                div()
                                                    .text_size(px(13.))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child("活动模式"),
                                            )
                                            .child(modes)
                                            .child(
                                                div()
                                                    .text_color(rgb(SUB))
                                                    .text_size(px(12.))
                                                    .child(hint),
                                            ),
                                    )
                                },
                            )
                            .child(controls),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(24.))
                    .h(px(59.))
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(rgb(INSET))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(if issue.is_some() { 0xff9696 } else { SUB }))
                            .child(issue.unwrap_or("更改即时生效，偏好保存在本机")),
                    )
                    .child(Self::button(cx, 51, "完成", Edit::Close, true).w(px(76.))),
            )
    }
}
