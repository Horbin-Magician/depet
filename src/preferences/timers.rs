use super::*;

impl Preferences {
    pub(super) fn timers(&self, s: Settings, cx: &mut Context<Self>) -> Div {
        let running = self.status.running;
        let kind = running.map_or(self.timer_kind, |r| r.kind);
        let seconds = running.map_or(u64::from(s.timers.minutes(kind)) * 60, |r| r.seconds);
        let mut card = div()
            .rounded(px(16.))
            .bg(rgb(PANEL))
            .px(px(18.))
            .py(px(12.))
            .flex()
            .flex_col()
            .gap(px(9.));
        let mut tabs = div().flex().gap(px(6.)).items_center();
        if let Some(active) = running {
            let label = if active.paused {
                "已暂停"
            } else {
                "进行中"
            };
            tabs = tabs
                .h(px(32.))
                .justify_between()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{}  ·  {}",
                    kind.label(),
                    label
                )))
                .child(
                    div()
                        .text_color(rgb(SUB))
                        .text_size(px(12.))
                        .child(format!("共 {} 分钟", active.total / 60)),
                );
        } else {
            for (i, k) in [Kind::Focus, Kind::Break, Kind::Countdown]
                .into_iter()
                .enumerate()
            {
                tabs = tabs.child(
                    Self::button(cx, 110 + i, k.label(), Edit::PickTimer(k), k == kind).flex_1(),
                );
            }
        }
        let mut actions = div().flex().items_center().gap(px(7.));
        if let Some(active) = running {
            actions = actions
                .child(Self::button(
                    cx,
                    116,
                    if active.paused { "继续" } else { "暂停" },
                    Edit::StartTimer(Command::PauseResume),
                    true,
                ))
                .child(Self::button(
                    cx,
                    117,
                    "结束",
                    Edit::StartTimer(Command::Stop),
                    false,
                ));
        } else {
            for (i, (text, n)) in [("−", -1), ("+", 1)].into_iter().enumerate() {
                actions = actions.child(
                    Self::button(cx, 113 + i, text, Edit::Minutes(kind, n), false)
                        .px_0()
                        .w(px(32.))
                        .text_size(px(17.)),
                );
            }
            actions = actions.child(Self::button(
                cx,
                115,
                "开始",
                Edit::StartTimer(Command::Start(kind)),
                true,
            ));
        }
        card = card.child(tabs).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .font_family(LATIN_FONT)
                        .text_size(px(34.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!("{:02}:{:02}", seconds / 60, seconds % 60)),
                )
                .child(actions),
        );
        if let Some(active) = running {
            let fraction = 1. - (active.seconds as f32 / active.total.max(1) as f32);
            card = card.child(
                div()
                    .w_full()
                    .h(px(4.))
                    .rounded_full()
                    .bg(rgb(INSET))
                    .child(
                        div()
                            .w(relative(fraction.clamp(0., 1.)))
                            .h_full()
                            .rounded_full()
                            .bg(rgb(GOLD)),
                    ),
            );
        }
        let detail = match (running, self.status.completed) {
            (None, Some(Kind::Focus)) if kind == Kind::Break => {
                "专注完成。提示期间可点击猫身开始休息。"
            }
            (None, Some(Kind::Break)) if kind == Kind::Focus => "休息结束。可以开始下一轮专注。",
            (None, Some(Kind::Countdown)) if kind == Kind::Countdown => "倒计时结束。",
            _ if kind == Kind::Focus => "专注时小猫安静趴下，结束后可点击猫身开始休息。",
            _ if kind == Kind::Break => "休息结束后点击猫身，可开始下一轮专注。",
            _ => "每次调整 1 分钟。关闭设置后计时继续。",
        };
        card = card.child(div().text_size(px(12.)).text_color(rgb(SUB)).child(detail));
        let mut reminders = Vec::new();
        for (i, (name, hint)) in [
            ("喝水提醒", "默认每 30 分钟"),
            ("久坐提醒", "默认每 45 分钟"),
            ("护眼提醒", "默认每 20 分钟"),
        ]
        .into_iter()
        .enumerate()
        {
            let id = 120 + i * 3;
            let n = s.timers.intervals[i];
            let mut control = div().flex().gap(px(12.)).items_center();
            if n != 0 {
                control = control.child(Self::stepper(
                    cx,
                    id,
                    format!("{n} 分钟"),
                    Edit::Interval(i, -5),
                    Edit::Interval(i, 5),
                ));
            }
            control = control.child(Self::toggle(cx, id + 2, n != 0, Edit::Reminder(i), name));
            reminders.push(Self::row(
                name,
                if n == 0 {
                    hint
                } else {
                    "每次调整 5 分钟"
                },
                control.into_any_element(),
            ));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(7.))
            .child(card)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(3.))
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("日常提醒"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(SUB))
                            .child("隐藏、勿扰或专注期间暂停"),
                    ),
            )
            .child(Self::group(reminders))
    }
}
