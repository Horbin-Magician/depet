use super::*;

#[derive(Default)]
pub(super) struct Preview {
    angle: Option<f32>,
    image: Option<Arc<RenderImage>>,
}

impl Preview {
    fn update(&mut self, graphics: &Graphics, look: Appearance, angle: f32, window: &mut Window) {
        if self.angle == Some(angle) {
            return;
        }
        if let Ok(new) = graphics.paint(
            Sprite::Portrait(look, angle),
            320,
            &mut Vec::new(),
            Power::Smooth,
        ) {
            self.angle = Some(angle);
            if let Some(old) = self.image.replace(new.image) {
                let _ = window.drop_image(old);
            }
        }
    }

    pub(super) fn view(&self, side: f32) -> impl IntoElement + use<> {
        let image = self.image.clone();
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if let Some(image) = image {
                    let _ = window.paint_image(bounds, bounds, Corners::default(), image, 0, false);
                }
            },
        )
        .size(px(side))
    }
}

impl Preferences {
    pub(super) fn update_previews(&mut self, active: Appearance, window: &mut Window) {
        let angle = self.native.orbit.borrow().angle();
        self.angle = Some(angle);
        for look in Appearance::ALL {
            if self.page == Page::Appearance || look == active {
                self.previews[look as usize].update(&self.graphics, look, angle, window);
            }
        }
    }

    pub(super) fn appearance(&self, active: Appearance, cx: &mut Context<Self>) -> Div {
        let mut cards = div().flex().gap(px(12.));
        for (i, look) in Appearance::ALL.into_iter().enumerate() {
            let selected = active == look;
            let (breed, tint) = match look {
                Appearance::Midnight => ("黑猫", 0x444361),
                Appearance::Westie => ("西高地白梗", 0x354f54),
            };
            let card = div()
                .id(("appearance", i))
                .role(Role::Button)
                .aria_label(format!("{}，{}", look.label(), breed))
                .aria_toggled(if selected {
                    Toggled::True
                } else {
                    Toggled::False
                })
                .tab_index(15 + i as isize)
                .cursor_pointer()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .rounded(px(16.))
                .border_2()
                .border_color(rgb(if selected { GOLD } else { INSET }))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(rgb(tint), 0.),
                    linear_color_stop(rgb(PANEL), 1.),
                ))
                .when(!selected, |d| d.hover(|d| d.border_color(rgb(SUB))))
                .focus_visible(|d| d.border_color(rgb(TEXT)))
                .child(self.previews[look as usize].view(158.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .px(px(14.))
                        .pb(px(14.))
                        .justify_between()
                        .items_center()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .child(
                                    div()
                                        .font_weight(FontWeight::BOLD)
                                        .text_size(px(16.))
                                        .child(look.label()),
                                )
                                .child(div().text_size(px(12.)).text_color(rgb(SUB)).child(breed)),
                        )
                        .child(
                            div()
                                .size(px(18.))
                                .rounded_full()
                                .border_2()
                                .border_color(rgb(if selected { GOLD } else { SUB }))
                                .flex()
                                .items_center()
                                .justify_center()
                                .when(selected, |d| {
                                    d.child(div().size(px(10.)).rounded_full().bg(rgb(GOLD)))
                                }),
                        ),
                )
                .on_click(
                    cx.listener(move |this, _, w, cx| this.edit(Edit::Appearance(look), w, cx)),
                );
            cards = cards.child(card);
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
                    .child(div().font_weight(FontWeight::SEMIBOLD).child("选择外观"))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(rgb(SUB))
                            .child("切换后保留陪伴记录"),
                    ),
            )
            .child(cards)
            .child(Self::group(vec![Self::view_controls(cx)]))
    }
}
