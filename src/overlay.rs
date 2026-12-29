//! A lazily allocated second GPUI surface. Only the yarn accepts input.
use super::{
    desktop::Desktop,
    geometry::Frame,
    native::Event,
    screen::{Placement, Screen},
};
use depet::{
    behavior::{Action, Pet},
    config::{Mode, Settings},
};
use gpui::{prelude::*, *};

#[derive(Clone, Copy)]
enum Sprite {
    Yarn(f32),
    Heart,
    Dream,
}

pub struct Overlay {
    desktop: Desktop,
    sprite: Sprite,
}

impl Overlay {
    pub fn new(window: &Window, at: Placement, passive: bool) -> Self {
        let desktop = Desktop::new(window, true, Some(at), Settings::default(), true);
        if passive {
            desktop.native.background();
        }
        Self {
            desktop,
            sprite: Sprite::Heart,
        }
    }

    pub fn hide(&self) {
        self.desktop.native.overlay(false, true);
    }

    pub fn input(&self, pet: &mut Pet, screen: Screen) -> bool {
        let native = &self.desktop.native;
        for event in std::mem::take(&mut *native.events.borrow_mut()) {
            if let Some(ball) = pet.ball {
                match event {
                    Event::Release {
                        anchor, velocity, ..
                    } => {
                        let [x, y] = screen.local(anchor);
                        pet.throw_ball(x, (y - 5.).max(0.), velocity.map(|v| v / screen.scale));
                    }
                    Event::Tap | Event::Jump => {
                        let sign = if ball.x < screen.world().width * 0.5 {
                            1.
                        } else {
                            -1.
                        };
                        pet.throw_ball(ball.x, ball.y, [315. * sign, 465.]);
                    }
                    Event::Yarn => pet.toggle_ball(),
                    _ => {}
                }
            }
        }
        native.pressed() && pet.ball.is_some()
    }

    pub fn sync(
        &mut self,
        pet: &Pet,
        screen: Screen,
        settings: Settings,
        pass: bool,
        cx: &mut Context<Self>,
    ) {
        let native = &self.desktop.native;
        let (sprite, mut p, interactive) = if let Some(ball) = pet.ball {
            let side = (34. * screen.scale).round() as i32;
            (
                Sprite::Yarn(pet.spin),
                Placement {
                    x: screen.location(ball.x)[0] - side / 2,
                    y: screen.work[3] - (ball.y * screen.scale).round() as i32 - side,
                    side,
                },
                true,
            )
        } else if pet.action == Action::Purr
            || (pet.action == Action::Sleep && settings.mode != Mode::Quiet)
        {
            let heart = pet.action == Action::Purr;
            let sprite = if heart { Sprite::Heart } else { Sprite::Dream };
            let mut p = screen.place(pet.body);
            let wave = (pet.age * 3.).sin();
            p.x += (if heart { 111. } else { 93. } * screen.scale).round() as i32;
            p.y += ((if heart { -6. } else { 18. } + 4. * wave) * screen.scale).round() as i32;
            p.side = ((if heart { 28. + 2. * wave } else { 37. }) * screen.scale).round() as i32;
            (sprite, p, false)
        } else {
            self.hide();
            return;
        };
        self.sprite = sprite;
        p.y = p.y.max(screen.work[1]);
        native.sync_overlay_style(settings);
        native.schedule(p);
        native.overlay(true, !interactive || pass);
        cx.notify();
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = match self.sprite {
            Sprite::Yarn(angle) => Frame::yarn(angle),
            Sprite::Heart => Frame::heart(),
            Sprite::Dream => Frame::dream(),
        };
        let scale = self.desktop.prepare_frame(&frame, window);
        super::art(frame, scale)
    }
}
