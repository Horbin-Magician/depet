//! Windows drawing port of the supplied Cat Cursor Effects.cs. Decorations
//! are composited using the rig's projected anchors, then excluded from input.
use depet::{behavior::Action, model::Reaction};
use std::ptr::{null, null_mut};
use windows_sys::{Win32::Graphics::GdiPlus as gd, w};

// PixelFormat32bppPARGB = id 11, 32 bits, GDI, Alpha, PAlpha.
const PARGB: i32 = 11 | (32 << 8) | 0x0002_0000 | 0x0004_0000 | 0x0008_0000;
const WHITE: u32 = 0xfafaf7;

fn fade(rgb: u32, k: f32) -> u32 {
    rgb | (((255. * k.clamp(0., 1.)) as u32) << 24)
}

macro_rules! owned {
    ($name:ident,$ty:ident,$drop:ident) => {
        struct $name(*mut gd::$ty);
        impl Drop for $name {
            fn drop(&mut self) {
                unsafe {
                    gd::$drop(self.0.cast());
                }
            }
        }
    };
}
owned!(Bitmap, GpBitmap, GdipDisposeImage);
owned!(Graphics, GpGraphics, GdipDeleteGraphics);
owned!(Path, GpPath, GdipDeletePath);
owned!(Pen, GpPen, GdipDeletePen);
owned!(Brush, GpSolidFill, GdipDeleteBrush);
owned!(Font, GpFontFamily, GdipDeleteFontFamily);
owned!(Format, GpStringFormat, GdipDeleteStringFormat);

impl Pen {
    fn new(color: u32, width: f32, round: bool) -> Option<Self> {
        let mut p = null_mut();
        unsafe {
            if gd::GdipCreatePen1(color, width, gd::UnitWorld, &mut p) != gd::Ok {
                return None;
            }
            if round {
                gd::GdipSetPenStartCap(p, gd::LineCapRound);
                gd::GdipSetPenEndCap(p, gd::LineCapRound);
                gd::GdipSetPenLineJoin(p, gd::LineJoinRound);
            }
        }
        Some(Self(p))
    }
}
impl Brush {
    fn new(color: u32) -> Option<Self> {
        let mut p = null_mut();
        (unsafe { gd::GdipCreateSolidFill(color, &mut p) } == gd::Ok).then(|| Self(p))
    }
}
impl Path {
    fn new() -> Option<Self> {
        let mut p = null_mut();
        (unsafe { gd::GdipCreatePath(gd::FillModeAlternate, &mut p) } == gd::Ok).then(|| Self(p))
    }
}

struct Label {
    path: Path,
    bounds: gd::RectF,
    size: f32,
}
impl Label {
    fn new(text: *const u16, fonts: &[*const u16], size: f32) -> Option<Self> {
        let font = fonts.iter().find_map(|name| {
            let mut p = null_mut();
            (unsafe { gd::GdipCreateFontFamilyFromName(*name, null_mut(), &mut p) } == gd::Ok)
                .then(|| Font(p))
        })?;
        let mut format = null_mut();
        unsafe {
            if gd::GdipStringFormatGetGenericTypographic(&mut format) != gd::Ok {
                return None;
            }
            let format = Format(format);
            let path = Path::new()?;
            if gd::GdipAddPathString(
                path.0,
                text,
                -1,
                font.0,
                gd::FontStyleBold,
                size,
                &gd::RectF::default(),
                format.0,
            ) != gd::Ok
            {
                return None;
            }
            let mut bounds = gd::RectF::default();
            if gd::GdipGetPathWorldBounds(path.0, &mut bounds, null(), null()) != gd::Ok {
                return None;
            }
            Some(Self { path, bounds, size })
        }
    }

    fn draw(&self, g: &Graphics, center: [f32; 2], tilt: f32, color: u32, outline: bool) {
        if color >> 24 == 0 {
            return;
        }
        let b = self.bounds;
        unsafe {
            let mut state = 0;
            if gd::GdipSaveGraphics(g.0, &mut state) != gd::Ok {
                return;
            }
            g.translate(center[0], center[1]);
            gd::GdipRotateWorldTransform(g.0, tilt * 57.3, gd::MatrixOrderPrepend);
            gd::GdipScaleWorldTransform(g.0, 1., -1., gd::MatrixOrderPrepend);
            g.translate(-b.X - b.Width / 2., -b.Y - b.Height / 2.);
            if outline
                && let Some(pen) = Pen::new(
                    fade(WHITE, (color >> 24) as f32 / 255. * 0.9),
                    self.size * 0.2,
                    true,
                )
            {
                gd::GdipDrawPath(g.0, pen.0, self.path.0);
            }
            if let Some(brush) = Brush::new(color) {
                gd::GdipFillPath(g.0, brush.0.cast(), self.path.0);
            }
            gd::GdipRestoreGraphics(g.0, state);
        }
    }
}

impl Graphics {
    fn translate(&self, x: f32, y: f32) {
        unsafe {
            gd::GdipTranslateWorldTransform(self.0, x, y, gd::MatrixOrderPrepend);
        }
    }
    fn oval(&self, [x, y, w, h]: [f32; 4], line: f32, alpha: f32) {
        let ink = fade(0x0a0a0a, alpha);
        unsafe {
            if let Some(brush) = Brush::new(fade(0xffffff, alpha)) {
                gd::GdipFillEllipse(self.0, brush.0.cast(), x, y, w, h);
            }
            if let Some(p) = Pen::new(ink, line, false) {
                gd::GdipDrawEllipse(self.0, p.0, x, y, w, h);
            }
            if w > 30.
                && let Some(p) = Pen::new(ink, line * 0.55, false)
            {
                gd::GdipDrawEllipse(self.0, p.0, x + 0.5, y + 0.2, w + 1.2, h - 2.);
            }
        }
    }
    fn heart(&self, x: f32, y: f32, r: f32, k: f32) {
        let Some(p) = Path::new() else { return };
        let points = [
            (0., -0.9),
            (-1.5, 0.1),
            (-0.8, 1.25),
            (0., 0.5),
            (0.8, 1.25),
            (1.5, 0.1),
            (0., -0.9),
        ]
        .map(|(a, b)| gd::PointF {
            X: x + r * a,
            Y: y + r * b,
        });
        unsafe {
            gd::GdipAddPathBeziers(p.0, points.as_ptr(), points.len() as i32);
            gd::GdipClosePathFigure(p.0);
            if let Some(pen) = Pen::new(fade(WHITE, k), 2.4, true) {
                gd::GdipDrawPath(self.0, pen.0, p.0);
            }
            if let Some(brush) = Brush::new(fade(0xe5b437, k)) {
                gd::GdipFillPath(self.0, brush.0.cast(), p.0);
            }
        }
    }
    fn purr(&self, r: Reaction) {
        for i in 0..4 {
            let k = r.t / 1.5 - i as f32 * 0.16;
            if k <= 0. || k >= 1. {
                continue;
            }
            let sign = if i % 2 == 0 { 1. } else { -1. };
            self.heart(
                r.head_x + sign * (17. + i as f32 * 4.) + (k * 8.).sin() * 2.,
                r.ear_y - 8. + 34. * k,
                5.5 + (i % 3) as f32 * 1.6,
                1. - k * k,
            );
        }
        let v = (r.t * 45.).sin();
        for side in [-1., 1.] {
            for (pos, alpha) in [(46., 0.75), (51., 0.35)] {
                let x = 120. + side * (pos + v);
                let c = x + side * 10. / 3.;
                if let Some(p) = Pen::new(fade(0x727272, alpha), 1.6, true) {
                    unsafe {
                        gd::GdipDrawBezier(self.0, p.0, x, 82., c, 89.3, c, 96.7, x, 104.);
                    }
                }
            }
        }
    }
    fn meow(&self, r: Reaction, label: &Label) {
        let pop = (r.t / 0.13).min(1.);
        let fade_out = ((r.t - 0.88) / 0.22).clamp(0., 1.);
        let size = 0.97 * (if pop < 1. { pop * 1.12 } else { 1. }) * (1. - fade_out * 0.35);
        if size <= 0.05 {
            return;
        }
        let sign = if r.heading.cos() > 0.2 { 1. } else { -1. };
        let w = (label.bounds.Width + 28.).max(60.);
        let half = w * 0.5 * size;
        self.translate(
            (r.head_x + sign * 26.).clamp(half + 4., 236. - half),
            (r.ear_y + 24.).min(199.),
        );
        unsafe {
            gd::GdipScaleWorldTransform(self.0, size, size, gd::MatrixOrderPrepend);
        }
        for (dx, dy, rad) in [(-sign * 14., -24., 4.2), (-sign * 18., -32., 2.6)] {
            self.oval(
                [dx - rad, dy - rad * 0.85, rad * 2., rad * 1.7],
                2.,
                1. - fade_out,
            );
        }
        unsafe {
            gd::GdipRotateWorldTransform(
                self.0,
                ((r.t * 18.).sin() * 0.02 + 0.02) * 57.3,
                gd::MatrixOrderPrepend,
            );
        }
        self.oval([-w / 2., -17., w, 34.], 3., 1. - fade_out);
        label.draw(self, [0., 0.], 0.03, fade(0x0a0a0a, 1. - fade_out), false);
    }
    fn sleep(&self, r: Reaction) {
        for i in 0..3 {
            let k = ((r.t - 1.2) / 2.7 + i as f32 / 3.).fract();
            let pos = [
                r.head_x + 12. + 17. * k + (k * 7.).sin() * 2.,
                r.ear_y + 2. + 36. * k,
            ];
            let ink = fade(0x262626, (k * 6.).min(1.) * (1. - k));
            if let Some(label) = Label::new(
                w!("Z"),
                &[
                    w!("Comic Sans MS"),
                    w!("Segoe Print"),
                    w!("Segoe UI Black"),
                    w!("Segoe UI"),
                ],
                9. + 9. * k,
            ) {
                label.draw(self, pos, 0.15, ink, true);
            }
        }
    }
    fn tap(&self, r: Reaction) {
        let k = (r.t - 0.09) / 0.3;
        if !(0.0..1.).contains(&k) {
            return;
        }
        let way = (r.heading.sin() * 0.42).atan2(r.heading.cos());
        for i in -2..=2 {
            let angle = way + i as f32 * 0.5;
            let inner = 9. + 7. * k;
            let outer = inner + 7. * (1. - k * 0.6);
            let x = angle.cos();
            let y = angle.sin() * 0.75;
            for (rgb, width) in [(WHITE, 4.1), (0x191919, 1.7)] {
                if let Some(p) = Pen::new(fade(rgb, 1. - k), width, true) {
                    unsafe {
                        gd::GdipDrawLine(
                            self.0,
                            p.0,
                            r.paw[0] + x * inner,
                            r.paw[1] + y * inner,
                            r.paw[0] + x * outer,
                            r.paw[1] + y * outer,
                        );
                    }
                }
            }
        }
    }
}

struct Runtime(usize);
impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe {
            gd::GdiplusShutdown(self.0);
        }
    }
}

pub struct Effects {
    meow: Option<Label>,
    // Declared last so the label is released before GDI+ shuts down.
    _runtime: Runtime,
}
impl Effects {
    pub fn new() -> Option<Self> {
        let mut token = 0;
        let input = gd::GdiplusStartupInput {
            GdiplusVersion: 1,
            SuppressExternalCodecs: 1,
            ..Default::default()
        };
        if unsafe { gd::GdiplusStartup(&mut token, &input, null_mut()) } != gd::Ok {
            return None;
        }
        let runtime = Runtime(token);
        let meow = Label::new(
            w!("喵！"),
            &[
                w!("Microsoft YaHei"),
                w!("Microsoft YaHei UI"),
                w!("Segoe UI"),
            ],
            23.,
        );
        Some(Self {
            meow,
            _runtime: runtime,
        })
    }

    pub fn paint(&self, r: Reaction, side: u32, body: &mut [u8]) -> Option<Vec<u8>> {
        if (r.action == Action::Sleep && r.t <= 1.2)
            || (r.action == Action::Bat && !(0.09..0.39).contains(&r.t))
        {
            return None;
        }
        let side = i32::try_from(side).ok()?;
        if !(1..=4096).contains(&side) || body.len() != (side * side * 4) as usize {
            return None;
        }
        let mut image = body.to_vec();
        // The borrowed pixel array outlives both the graphics and bitmap.
        // The copy is modified only by GDI+ until both handles are dropped.
        unsafe {
            let mut bitmap = null_mut();
            if gd::GdipCreateBitmapFromScan0(
                side,
                side,
                side * 4,
                PARGB,
                image.as_mut_ptr(),
                &mut bitmap,
            ) != gd::Ok
            {
                return None;
            }
            let bitmap = Bitmap(bitmap);
            let mut g = null_mut();
            if gd::GdipGetImageGraphicsContext(bitmap.0.cast(), &mut g) != gd::Ok {
                return None;
            }
            let g = Graphics(g);
            gd::GdipSetSmoothingMode(g.0, gd::SmoothingModeAntiAlias);
            gd::GdipSetPixelOffsetMode(g.0, gd::PixelOffsetModeHalf);
            gd::GdipSetInterpolationMode(g.0, gd::InterpolationModeHighQualityBicubic);
            g.translate(-r.origin[0] * r.scale, side as f32 + r.origin[1] * r.scale);
            gd::GdipScaleWorldTransform(g.0, r.scale, -r.scale, gd::MatrixOrderPrepend);
            match r.action {
                Action::Meow => g.meow(r, self.meow.as_ref()?),
                Action::Purr => g.purr(r),
                Action::Sleep => g.sleep(r),
                Action::Bat => g.tap(r),
                _ => return None,
            }
        }
        // Never expand the interactive region for floating marks. A mark
        // crossing the ear stays above it without duplicating the edge alpha.
        for (base, finished) in body
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(image.as_chunks_mut::<4>().0)
        {
            if !crate::shadow::effect(base) {
                *base = *finished;
                *finished = [0; 4];
            }
        }
        Some(image)
    }
}
