//! A lazily allocated second GPUI surface. Only the yarn accepts input.
use super::{
    desktop::Desktop,
    graphics::{Graphics, Sprite},
    native::{Event, Role},
    screen::{Placement, Screen},
};
use depet::{behavior::Pet, config::Settings};
use gpui::{prelude::*, *};

pub struct Overlay {
    desktop: Desktop,
    sprite: Sprite<'static>,
}

impl Overlay {
    pub fn new(window: &Window, at: Placement, graphics: Graphics) -> Self {
        let desktop = Desktop::new(window, Role::Yarn, at, Settings::default(), graphics);
        Self {
            desktop,
            sprite: Sprite::Yarn(0.),
        }
    }

    pub fn hide(&self) {
        self.desktop.native.overlay(false, true);
    }

    pub fn input(&self, pet: &mut Pet, screen: Screen) {
        let native = &self.desktop.native;
        for event in std::mem::take(&mut *native.events.borrow_mut()) {
            if let Some(ball) = pet.ball {
                match event {
                    Event::Release {
                        placement: Placement { x, y, side },
                        velocity,
                        ..
                    } => {
                        let [x, y] = screen.local([x + side / 2, y + side]);
                        pet.throw_ball(x, y.max(0.), velocity.map(|v| v / screen.scale));
                    }
                    Event::Tap(_) | Event::Jump => {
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
        let grip = native
            .position()
            .filter(|_| native.pressed() && pet.ball.is_some())
            .map(|p| screen.local([p.x + p.side / 2, p.y + p.side]));
        pet.grip_ball(grip);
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
        let Some(ball) = pet.ball else {
            self.hide();
            return;
        };
        let side = (34. * screen.scale).round() as i32;
        let mut p = Placement {
            x: screen.location(ball.x)[0] - side / 2,
            y: screen.work[3] - (ball.y * screen.scale).round() as i32 - side,
            side,
        };
        self.sprite = Sprite::Yarn(pet.spin);
        p.y = p.y.max(screen.work[1]);
        native.sync_overlay_style(settings);
        let moving = native.schedule(p);
        native.overlay(true, pass);
        // Like the cat, a moving ball will be redrawn by the placement event.
        if !moving {
            cx.notify();
        }
    }
}

impl Render for Overlay {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.desktop.render(self.sprite, window)
    }
}
