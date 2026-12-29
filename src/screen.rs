//! Screen pixels on one side of this module, local logical pet units on the other.
pub use depet::model::FOOT;
use depet::model::SIDE;
use depet::physics::{Body, PET_MARGIN, World};
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint},
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        WindowsAndMessaging::GetCursorPos,
    },
};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Placement {
    pub x: i32,
    pub y: i32,
    pub side: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    pub work: [i32; 4],
    pub scale: f32,
}

pub fn cursor() -> Option<[i32; 2]> {
    let mut point = POINT::default();
    (unsafe { GetCursorPos(&mut point) } != 0).then_some([point.x, point.y])
}

impl Screen {
    pub fn resolve(at: [i32; 2], zoom: u16) -> Option<Self> {
        let m = unsafe { MonitorFromPoint(POINT { x: at[0], y: at[1] }, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(m, &mut info) } == 0 {
            return None;
        }
        let mut x = 96;
        let mut y = 96;
        if unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) } != 0 {
            x = 96;
        }
        Some(Self::from_rect(info.rcWork, zoom, x))
    }

    fn from_rect(rect: RECT, zoom: u16, dpi: u32) -> Self {
        let work = [rect.left, rect.top, rect.right, rect.bottom];
        let limit = ((work[2] - work[0]) as f32 / SIDE).min((work[3] - work[1]) as f32 / FOOT);
        let scale = (zoom as f32 * dpi as f32 / 9600.).min(limit).max(0.1);
        Self { work, scale }
    }

    pub fn world(self) -> World {
        let [left, top, right, bottom] = self.work;
        World {
            width: (right - left) as f32 / self.scale,
            height: (bottom - top) as f32 / self.scale,
        }
    }

    pub fn side(self) -> i32 {
        (SIDE * self.scale).round() as i32
    }

    pub fn contains(self, p: [i32; 2]) -> bool {
        let [l, t, r, b] = self.work;
        p[0] >= l && p[0] < r && p[1] >= t && p[1] < b
    }

    pub fn local(self, p: [i32; 2]) -> [f32; 2] {
        [
            p[0].saturating_sub(self.work[0]) as f32 / self.scale,
            self.work[3].saturating_sub(p[1]) as f32 / self.scale,
        ]
    }

    pub fn start_x(self, saved: Option<[i32; 2]>) -> f32 {
        let world = self.world();
        let x = saved
            .filter(|&at| self.contains(at))
            .map_or(world.width * 0.74, |at| self.local(at)[0]);
        world.limit(x, PET_MARGIN)
    }

    pub fn location(self, x: f32) -> [i32; 2] {
        [
            self.work[0] + (x * self.scale).round() as i32,
            self.work[3] - 1,
        ]
    }

    pub fn place(self, b: Body) -> Placement {
        Placement {
            x: self.work[0] + ((b.x - SIDE * 0.5) * self.scale).round() as i32,
            y: self.work[3] - ((b.y + FOOT) * self.scale).round() as i32,
            side: self.side(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn anchor_survives_negative_origin_dpi_and_taskbar() {
        for dpi in [96, 120, 144, 192] {
            for zoom in [50, 100, 150, 300] {
                let s = Screen::from_rect(
                    RECT {
                        left: -1920,
                        top: -250,
                        right: 0,
                        bottom: 820,
                    },
                    zoom,
                    dpi,
                );
                let p = s.place(Body::new(200., 0.));
                assert_eq!(p.y + (FOOT * s.scale).round() as i32, 820);
                assert!((s.local(s.location(200.))[0] - 200.).abs() <= 1.);
            }
        }
    }

    #[test]
    fn large_cat_fits_small_work_area() {
        let s = Screen::from_rect(
            RECT {
                left: 24,
                top: 0,
                right: 710,
                bottom: 430,
            },
            300,
            192,
        );
        assert!(s.world().height >= FOOT - 0.01);
        assert!(s.world().width >= SIDE - 0.01);
    }

    #[test]
    fn restore_survives_unplug_portrait_and_all_taskbar_edges() {
        let saved = [-1440, 777];
        let layouts = [
            RECT {
                left: 48,
                top: -200,
                right: 1080,
                bottom: 1720,
            },
            RECT {
                left: 0,
                top: -152,
                right: 1080,
                bottom: 1720,
            },
            RECT {
                left: 0,
                top: -200,
                right: 1032,
                bottom: 1720,
            },
            RECT {
                left: 0,
                top: -200,
                right: 1080,
                bottom: 1672,
            },
        ];
        for r in layouts {
            for dpi in [96, 120, 144, 192] {
                let s = Screen::from_rect(r, 175, dpi);
                for old in [
                    None,
                    Some(saved),
                    Some([i32::MIN, i32::MAX]),
                    Some([r.left, r.bottom - 1]),
                ] {
                    let x = s.start_x(old);
                    let p = s.place(Body::new(x, 0.));
                    assert!(s.contains(s.location(x)));
                    assert_eq!(p.y + (FOOT * s.scale).round() as i32, r.bottom);
                    assert!(p.y >= r.top);
                    assert!((s.start_x(Some(s.location(x))) - x).abs() <= 1.);
                }
            }
        }
    }
}
