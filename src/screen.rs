//! Screen pixels on one side of this module, local logical pet units on the other.
use depet::config::Settings;
use depet::model::{FOOT, SIDE};
use depet::physics::{Body, PET_MARGIN, World};
#[cfg(windows)]
use windows_sys::Win32::{
    Foundation::{LPARAM, POINT, RECT as Rect},
    Graphics::Gdi::{
        EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint,
    },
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

#[cfg(windows)]
pub fn cursor() -> Option<[i32; 2]> {
    let mut point = POINT::default();
    (unsafe { GetCursorPos(&mut point) } != 0).then_some([point.x, point.y])
}

#[cfg(windows)]
pub fn monitor_at(point: POINT) -> Option<(HMONITOR, MONITORINFO)> {
    let monitor = unsafe { MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    (unsafe { GetMonitorInfoW(monitor, &mut info) } != 0).then_some((monitor, info))
}

impl Screen {
    pub fn for_pet(at: [i32; 2], settings: Settings) -> Option<Self> {
        Some(Self::resolve(at, settings.zoom)?.constrained(at[0], settings))
    }

    // Restrict the simulation itself, not just rendering. Walking, yaw,
    // toys and air collisions share one contiguous safe work area.
    fn constrained(mut self, x: i32, settings: Settings) -> Self {
        if !settings.restricted() {
            return self;
        }
        let [l, _, r, _] = self.work;
        let px = |p: u8| l + ((r - l) as f32 * p as f32 / 100.).round() as i32;
        if let Some([a, b]) = settings
            .lanes()
            .into_iter()
            .filter(|[a, b]| b - a >= 10)
            .map(|[a, b]| [px(a), px(b)])
            .min_by_key(|&[a, b]| x.abs_diff(x.clamp(a, b)))
        {
            self.work[0] = a;
            self.work[2] = b;
            self.scale = self.scale.min(((b - a) as f32 / SIDE).max(0.1));
        }
        self
    }

    #[cfg(windows)]
    pub fn all(zoom: u16) -> Vec<Self> {
        unsafe extern "system" fn visit(_: HMONITOR, _: HDC, rect: *mut Rect, data: LPARAM) -> i32 {
            // The vector is local to this synchronous enumeration.
            unsafe {
                let r = *rect;
                let centers = &mut *(data as *mut Vec<[i32; 2]>);
                centers.push([
                    r.left + (r.right - r.left) / 2,
                    r.top + (r.bottom - r.top) / 2,
                ]);
            }
            1
        }
        let mut centers = Vec::<[i32; 2]>::new();
        unsafe {
            EnumDisplayMonitors(
                std::ptr::null_mut(),
                std::ptr::null(),
                Some(visit),
                (&raw mut centers) as LPARAM,
            );
        }
        centers
            .into_iter()
            .filter_map(|p| Self::resolve(p, zoom))
            .collect()
    }

    #[cfg(windows)]
    pub fn resolve(at: [i32; 2], zoom: u16) -> Option<Self> {
        let (m, info) = monitor_at(POINT { x: at[0], y: at[1] })?;
        let mut x = 96;
        let mut y = 96;
        if unsafe { GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y) } != 0 {
            x = 96;
        }
        Some(Self::from_rect(info.rcWork, zoom, x))
    }

    fn from_rect(rect: Rect, zoom: u16, dpi: u32) -> Self {
        let work = [rect.left, rect.top, rect.right, rect.bottom];
        let limit = ((work[2] - work[0]) as f32 / SIDE).min((work[3] - work[1]) as f32 / FOOT);
        let scale = (zoom as f32 * dpi as f32 / 9600.)
            .min(limit)
            .clamp(0.1, 4096. / SIDE);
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

    // The window side is rounded to pixels. Keep the original scale for the
    // foot offset unless capture ended on a different DPI before resizing.
    fn foot_offset(self, side: i32) -> i32 {
        let scale = if side == self.side() {
            self.scale
        } else {
            side as f32 / SIDE
        };
        (FOOT * scale).round() as i32
    }

    pub fn anchor(self, p: Placement) -> [i32; 2] {
        [p.x + p.side / 2, p.y + self.foot_offset(p.side)]
    }

    pub fn place(self, b: Body) -> Placement {
        let side = self.side();
        Placement {
            x: self.location(b.x)[0] - side / 2,
            y: self.work[3] - (b.y * self.scale).round() as i32 - self.foot_offset(side),
            side,
        }
    }
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Default)]
#[repr(C)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct Display {
    frame: Rect,
    work: Rect,
}

#[cfg(target_os = "macos")]
unsafe extern "C" {
    fn depet_displays(out: *mut Display, capacity: usize) -> usize;
    fn depet_cursor(point: *mut i32);
}

#[cfg(target_os = "macos")]
pub fn cursor() -> Option<[i32; 2]> {
    let mut point = [0; 2];
    unsafe { depet_cursor(point.as_mut_ptr()) };
    Some(point)
}

#[cfg(target_os = "macos")]
impl Display {
    fn list() -> impl Iterator<Item = Self> {
        let mut displays = [Self::default(); 32];
        let count = unsafe { depet_displays(displays.as_mut_ptr(), displays.len()) };
        displays.into_iter().take(count)
    }

    fn nearest([x, y]: [i32; 2]) -> Option<Self> {
        Self::list().min_by_key(|d| {
            let r = d.frame;
            let dx = x.abs_diff(x.clamp(r.left, r.right - 1)) as u64;
            let dy = y.abs_diff(y.clamp(r.top, r.bottom - 1)) as u64;
            (dx * dx).saturating_add(dy * dy)
        })
    }
}

#[cfg(target_os = "macos")]
impl Screen {
    // AppKit layout, global mouse locations and Quartz window lists use points.
    // Only the final image rasterization multiplies by the backing scale.
    pub fn all(zoom: u16) -> Vec<Self> {
        Display::list()
            .map(|d| Self::from_rect(d.work, zoom, 96))
            .collect()
    }

    pub fn resolve(at: [i32; 2], zoom: u16) -> Option<Self> {
        Some(Self::from_rect(Display::nearest(at)?.work, zoom, 96))
    }

    pub fn monitor(self) -> Option<Rect> {
        let [l, t, r, b] = self.work;
        Some(Display::nearest([l + (r - l) / 2, t + (b - t) / 2])?.frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusion_chooses_a_safe_connected_strip_even_on_negative_origins() {
        let wide = Screen {
            work: [-2000, -280, 0, 1110],
            scale: 2.,
        };
        let s = Settings {
            exclude: true,
            activity_range: [10, 85],
            forbidden: [35, 65],
            ..Settings::default()
        };
        let left = wide.constrained(-1550, s);
        let right = wide.constrained(-550, s);
        assert_eq!(left.work, [-1800, -280, -1300, 1110]);
        assert_eq!(right.work, [-700, -280, -300, 1110]);
        assert_eq!(wide.constrained(-880, s), right);
        let narrow = wide.constrained(
            -1800,
            Settings {
                activity_range: [0, 10],
                ..s
            },
        );
        assert!(narrow.world().width >= SIDE - 0.01);
        for at in [left, right, narrow] {
            let pos = at.location(at.start_x(Some([-1100, 0])));
            assert!(at.contains(pos));
            assert!(!(-1300..-700).contains(&pos[0]));
        }
    }
    #[test]
    fn anchor_survives_negative_origin_dpi_and_taskbar() {
        for dpi in [96, 120, 144, 192] {
            for zoom in 50..=300 {
                let s = Screen::from_rect(
                    Rect {
                        left: -1920,
                        top: -250,
                        right: 0,
                        bottom: 820,
                    },
                    zoom,
                    dpi,
                );
                let p = s.place(Body::new(200., 0.));
                assert_eq!(s.anchor(p), [s.location(200.)[0], 820]);
                assert!((s.local(s.location(200.))[0] - 200.).abs() <= 1.);
            }
        }
    }

    #[test]
    fn large_cat_fits_small_work_area() {
        let s = Screen::from_rect(
            Rect {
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
            Rect {
                left: 48,
                top: -200,
                right: 1080,
                bottom: 1720,
            },
            Rect {
                left: 0,
                top: -152,
                right: 1080,
                bottom: 1720,
            },
            Rect {
                left: 0,
                top: -200,
                right: 1032,
                bottom: 1720,
            },
            Rect {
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
