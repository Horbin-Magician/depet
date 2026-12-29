//! Windows GPUI feasibility probe. No upstream artwork or animation code.
use gpui::{prelude::*, *};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::RECT,
    Graphics::Gdi::{CreateEllipticRgn, DeleteObject, SetWindowRgn},
    UI::WindowsAndMessaging::*,
};

struct Probe {
    lit: bool,
}

impl Render for Probe {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let eye = if self.lit { 0xffbf38 } else { 0x79e6be };
        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .size(px(120.))
                    .rounded_full()
                    .bg(rgb(0x151519))
                    .border_2()
                    .border_color(rgb(0xfff8e8))
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap(px(18.))
                    .children((0..2).map(move |_| {
                        div()
                            .w(px(16.))
                            .h(px(22.))
                            .rounded_full()
                            .bg(rgb(eye))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(div().w(px(5.)).h(px(16.)).rounded_full().bg(rgb(0x151519)))
                    }))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| {
                            this.lit = !this.lit;
                            cx.notify();
                        }),
                    )
                    .on_mouse_down(MouseButton::Right, |_, _, cx| cx.quit()),
            )
    }
}

fn configure(window: &Window, clip: bool) {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).unwrap().as_raw()
    else {
        panic!("Windows required")
    };
    let hwnd = handle.hwnd.get() as *mut _;
    // The borrowed window is live on the UI thread. The OS owns the region only on success.
    unsafe {
        let side = (180. * window.scale_factor()).round() as i32;
        let original = GetWindowLongW(hwnd, GWL_STYLE) as u32;
        SetWindowLongW(
            hwnd,
            GWL_STYLE,
            ((original & !WS_OVERLAPPEDWINDOW) | WS_POPUP) as i32,
        );
        assert_ne!(
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                side,
                side,
                SWP_NOMOVE | SWP_NOACTIVATE | SWP_FRAMECHANGED
            ),
            0
        );
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(hwnd, GWL_EXSTYLE, (style | WS_EX_NOACTIVATE) as i32);
        assert_ne!(
            GetWindowLongW(hwnd, GWL_EXSTYLE) as u32 & WS_EX_NOACTIVATE,
            0
        );
        if clip {
            let mut rect = RECT::default();
            assert_ne!(GetWindowRect(hwnd, &mut rect), 0);
            let w = rect.right - rect.left;
            let h = rect.bottom - rect.top;
            let d = (120. * window.scale_factor()).round() as i32;
            let (x, y) = ((w - d) / 2, (h - d) / 2);
            let region = CreateEllipticRgn(x, y, x + d, y + d);
            assert!(!region.is_null());
            if SetWindowRgn(hwnd, region, 1) == 0 {
                DeleteObject(region);
                panic!("SetWindowRgn failed");
            }
        }
    }
}

fn main() {
    let clip = !std::env::args().any(|arg| arg == "--raw");
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(180.), px(180.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                kind: WindowKind::PopUp,
                titlebar: None,
                focus: false,
                is_resizable: false,
                window_background: WindowBackgroundAppearance::Transparent,
                ..Default::default()
            },
            move |window, cx| {
                configure(window, clip);
                cx.new(|_| Probe { lit: true })
            },
        )
        .detach_and_log_err(cx);
    });
}
