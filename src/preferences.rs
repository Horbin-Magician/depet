//! GPUI preferences. All edits use the same settings as the tray commands.
use crate::{
    graphics::{Graphics, Sprite},
    native::Native,
    startup,
};
use depet::config::{Mode, Power, Settings};
use gpui::{prelude::*, *};
use std::rc::Rc;
use std::sync::Arc;

const BG: u32 = 0x191920;
const PANEL: u32 = 0x24242e;
const INSET: u32 = 0x31313e;
const TEXT: u32 = 0xf9f6ed;
const SUB: u32 = 0xb1b1c4;
const GOLD: u32 = 0xffc458;

#[derive(Clone, Copy)]
enum Edit {
    Page(usize),
    Mode(Mode),
    Zoom(i32),
    Opacity(i32),
    Activity(u8),
    Nap(i32),
    Volume(i32),
    Top,
    Audio,
    Fullscreen,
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
    portrait: Option<Arc<RenderImage>>,
    native: Rc<Native>,
    focus: FocusHandle,
    page: usize,
    startup: Option<bool>,
    last: Settings,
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
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        Self {
            portrait: None,
            graphics,
            angle: None,
            native,
            focus,
            page: 0,
            startup: startup::enabled().ok(),
            last,
            message: None,
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        let mut s = self.native.settings.get();
        s.location = None;
        if self.last != s
            || self.message != self.native.issue.get()
            || self.angle != Some(self.native.orbit.borrow().angle())
        {
            self.last = s;
            self.message = self.native.issue.get();
            cx.notify();
        }
    }

    fn edit(&mut self, edit: Edit, window: &mut Window, cx: &mut Context<Self>) {
        let mut s = self.native.settings.get();
        match edit {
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
                return;
            }
            Edit::ResetView => {
                self.native.orbit.replace(Default::default());
                return;
            }
            Edit::Mode(mode) => s.select(mode),
            Edit::Zoom(step) => s.zoom = (s.zoom as i32 + step).clamp(50, 300) as u16,
            Edit::Opacity(step) => s.opacity = (s.opacity as i32 + step).clamp(30, 100) as u8,
            Edit::Volume(step) => s.volume = (s.volume as i32 + step).clamp(0, 100) as u8,
            Edit::Activity(n) => s.activity = n,
            Edit::Nap(step) => s.sleep_minutes = (s.sleep_minutes as i32 + step).clamp(1, 30) as u8,
            Edit::Top => s.topmost = !s.topmost,
            Edit::Audio => s.audio = !s.audio,
            Edit::Fullscreen => s.hide_fullscreen = !s.hide_fullscreen,
            Edit::Shortcut => s.shortcut = !s.shortcut,
            Edit::Startup => {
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
        self.native.configure(s);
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
            .when(matches!(action, Edit::Mode(_) | Edit::Activity(_)), |d| {
                d.aria_toggled(if on { Toggled::True } else { Toggled::False })
            })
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
            panel = panel.child(row);
        }
        panel
    }

    fn appearance(s: Settings, cx: &mut Context<Self>) -> Div {
        Self::group(vec![
            Self::row(
                "桌宠大小",
                "100% 为 Midnight 默认大小",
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
                "让小猫显示在其他窗口上方",
                Self::toggle(cx, 24, s.topmost, Edit::Top, "始终置顶"),
            ),
            Self::row(
                "3D 视角",
                "按住 Shift 左右拖动猫身旋转",
                div()
                    .flex()
                    .gap(px(6.))
                    .child(Self::button(cx, 25, "回正", Edit::ResetView, false).px(px(12.)))
                    .child(Self::button(cx, 26, "转一圈", Edit::Turn, false).px(px(12.)))
                    .into_any_element(),
            ),
        ])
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
                "单击喵叫，来回抚摸会呼噜",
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

    fn system(&self, s: Settings, cx: &mut Context<Self>) -> Div {
        let startup = if let Some(on) = self.startup {
            Self::toggle(cx, 41, on, Edit::Startup, "开机启动")
        } else {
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
            Self::row("开机启动", "登录 Windows 后启动当前程序", startup),
            Self::row(
                "全局召回快捷键",
                "Ctrl + Alt + Shift + D",
                Self::toggle(cx, 42, s.shortcut, Edit::Shortcut, "全局召回快捷键"),
            ),
        ])
    }
}

impl Render for Preferences {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let s = self.native.settings.get();
        let mut tabs = div()
            .flex()
            .gap(px(5.))
            .bg(rgb(PANEL))
            .rounded(px(12.))
            .p(px(4.));
        for (i, name) in ["外观", "互动", "系统"].into_iter().enumerate() {
            tabs = tabs.child(
                Self::button(cx, i, name, Edit::Page(i), false)
                    .role(Role::Tab)
                    .aria_selected(self.page == i)
                    .flex_1()
                    .bg(rgb(if self.page == i { 0x414151 } else { PANEL }))
                    .text_color(rgb(if self.page == i { TEXT } else { SUB })),
            );
        }
        let mut modes = div().flex().gap(px(7.));
        for (i, mode) in Mode::ALL.into_iter().enumerate() {
            modes = modes.child(
                Self::button(cx, 10 + i, mode.label(), Edit::Mode(mode), mode == s.mode).flex_1(),
            );
        }
        let hint = match s.mode {
            Mode::Free => "沿桌面底边自由散步，累了就趴下休息。",
            Mode::Follow => "沿底边追随鼠标，拖动后暂停跟随 3 秒。",
            Mode::Stay => "留在你放下的位置，安静陪伴。",
            Mode::Quiet => "趴睡、静音并穿透鼠标。单击托盘猫脸即可恢复。",
        };
        let controls = match self.page {
            1 => Self::interaction(s, cx),
            2 => self.system(s, cx),
            _ => Self::appearance(s, cx),
        };
        let issue = self.native.issue.get();
        let angle = self.native.orbit.borrow().angle();
        if self.angle != Some(angle) {
            self.angle = Some(angle);
            if let Ok(new) =
                self.graphics
                    .paint(Sprite::Portrait(angle), 180, &mut Vec::new(), Power::Smooth)
                && let Some(old) = self.portrait.replace(new.image)
            {
                let _ = window.drop_image(old);
            }
        }
        let portrait = self.portrait.clone();
        let mascot = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if let Some(image) = portrait {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                }
            },
        )
        .size(px(76.));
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
            .font_family("Microsoft YaHei UI")
            .flex()
            .flex_col()
            .child(
                div().id("content").flex_1().overflow_y_scroll().child(
                    div()
                        .flex()
                        .flex_col()
                        .px(px(23.))
                        .pt(px(10.))
                        .pb(px(12.))
                        .gap(px(14.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(mascot)
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .child(
                                            div()
                                                .font_family("Segoe UI")
                                                .text_size(px(26.))
                                                .font_weight(FontWeight::BOLD)
                                                .child("DePet"),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(12.))
                                                .text_color(rgb(SUB))
                                                .child("Midnight  ·  3D 桌宠"),
                                        ),
                                )
                                .child(Self::button(cx, 50, "召回桌宠", Edit::Summon, false)),
                        )
                        .child(tabs)
                        .child(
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
                                .child(div().text_color(rgb(SUB)).text_size(px(12.)).child(hint)),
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
