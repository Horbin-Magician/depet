//! Windows desktop companion prototype. No upstream assets.
#![cfg_attr(not(test), windows_subsystem = "windows")]
mod desktop;
mod drag;
mod geometry;
mod native;
mod tray;

use desktop::Desktop;
use geometry::{Frame, RIM, SIDE, Shape};
use gpui::{prelude::*, *};
use std::time::{Duration, Instant};

struct Pet {
    desktop: Desktop,
    start: Instant,
}

impl Pet {
    fn new(window: &Window, clip: bool, cx: &mut Context<Self>) -> Self {
        cx.spawn(async move |this, cx| {
            let mut delay = 33;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                let Ok(next) = this.update(cx, |pet, cx| {
                    if !pet.desktop.native.visible() {
                        return 250;
                    }
                    cx.notify();
                    if pet.desktop.native.dragging() {
                        16
                    } else {
                        33
                    }
                }) else {
                    break;
                };
                delay = next;
            }
        })
        .detach();
        Self {
            desktop: Desktop::new(window, clip),
            start: Instant::now(),
        }
    }
}

fn paint(window: &mut Window, shape: &Shape, border: bool) {
    let points: Vec<_> = shape
        .points
        .iter()
        .map(|&[x, y]| point(px(x), px(y)))
        .collect();
    let (mut builder, color) = if border {
        (PathBuilder::stroke(px(2. * RIM)), 0xfff8e9)
    } else {
        (PathBuilder::fill(), shape.color)
    };
    builder.add_polygon(&points, true);
    if let Ok(path) = builder.build() {
        window.paint_path(path, rgb(color));
    }
}

impl Render for Pet {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let frame = Frame::sample(
            self.start.elapsed().as_secs_f32(),
            self.desktop.native.golden.get(),
            self.desktop.native.dragging(),
        );
        self.desktop.sync_mask(&frame, window.scale_factor());
        div().size_full().child(
            canvas(
                |_, _, _| (),
                move |_, _, window, _| {
                    for shape in &frame.parts {
                        paint(window, shape, true);
                    }
                    for shape in frame.parts.iter().chain(&frame.details) {
                        paint(window, shape, false);
                    }
                },
            )
            .size_full(),
        )
    }
}

fn main() {
    let clip = !std::env::args().any(|arg| arg == "--raw");
    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(SIDE), px(SIDE)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                kind: WindowKind::PopUp,
                titlebar: None,
                focus: false,
                show: false,
                is_resizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| cx.new(|cx| Pet::new(window, clip, cx)),
        )
        .detach_and_log_err(cx);
    });
}
