//! Original black kitten. One set of contours drives paint and hit testing.
use crate::rig::Rig;
use std::f32::consts::TAU;

pub const SIDE: f32 = 180.;
pub const RIM: f32 = 1.8;
pub type Pt = [f32; 2];
pub type Contour = Vec<Pt>;

const INK: u32 = 0x13131d;
const FUR: u32 = 0x1c1c29;
const LIGHT: u32 = 0x36364c;

pub struct Shape {
    pub points: Contour,
    pub color: u32,
}

pub struct Frame {
    pub parts: Vec<Shape>,
    pub details: Vec<Shape>,
}

fn oval(x: f32, y: f32, rx: f32, ry: f32) -> Contour {
    (0..40)
        .map(|i| {
            let (s, c) = (i as f32 * TAU / 40.).sin_cos();
            [x + rx * c, y + ry * s]
        })
        .collect()
}

// Curves are sampled once, avoiding separate approximations in GPUI and GDI.
fn curve(start: Pt, segments: &[[Pt; 3]]) -> Contour {
    let mut points = vec![start];
    let mut from = start;
    for &[a, b, end] in segments {
        for i in 1..=16 {
            let t = i as f32 / 16.;
            let s = 1. - t;
            points.push(std::array::from_fn(|j| {
                s * s * s * from[j] + 3. * s * t * (s * a[j] + t * b[j]) + t * t * t * end[j]
            }));
        }
        from = end;
    }
    if points.first() == points.last() {
        points.pop();
    }
    points
}

// A contour around two joint centers with round caps.
fn bone(from: Pt, to: Pt, radius: f32) -> Contour {
    let angle = (to[1] - from[1]).atan2(to[0] - from[0]);
    let mut points = Vec::with_capacity(26);
    for (p, base) in [(to, -0.25), (from, 0.25)] {
        for i in 0..=12 {
            let (y, x) = (angle + TAU * (base + i as f32 / 24.)).sin_cos();
            points.push([p[0] + radius * x, p[1] + radius * y]);
        }
    }
    points
}

fn bend(points: &mut [Pt], pivot: Pt, dest: Pt, scale: Pt, angle: f32) {
    let (s, c) = angle.sin_cos();
    for p in points {
        let (x, y) = ((p[0] - pivot[0]) * scale[0], (p[1] - pivot[1]) * scale[1]);
        *p = [dest[0] + x * c - y * s, dest[1] + x * s + y * c];
    }
}

impl Frame {
    pub fn sample(seconds: f32, golden: bool, held: bool) -> Self {
        Self::pose(&Rig {
            age: seconds,
            golden,
            held: if held { 1. } else { 0. },
            ..Default::default()
        })
    }

    fn part(&mut self, color: u32, points: Contour) {
        self.parts.push(Shape { color, points });
    }
    fn detail(&mut self, color: u32, points: Contour) {
        self.details.push(Shape { color, points });
    }

    pub fn pose(r: &Rig) -> Self {
        let mut f = Self {
            parts: Vec::with_capacity(20),
            details: Vec::with_capacity(28),
        };
        let walk = r.walking;
        let breath = (r.age * 2.3).sin();
        let bounce = walk * r.phase.sin().abs();
        let hip = [
            82. + 8. * walk - 5. * r.side * walk,
            119. - 6. * bounce + 9. * r.nap + 3. * r.squat - 9. * r.stretch,
        ];
        let rolling = (0.5 * r.roll).sin();
        let wave = (r.age * 2.).sin();
        let (tx, ty) = (148. + wave * 15., 85. + 9. * (r.age * 2. + 0.5).cos());
        let mut tail = curve(
            [93., 133.],
            &[
                [[139., 137.], [tx - 18., ty + 25.], [tx - 7., ty - 3.]],
                [[tx - 3., ty - 13.], [tx + 11., ty - 7.], [tx + 7., ty + 4.]],
                [[tx - 4., ty + 32.], [156., 156.], [93., 148.]],
                [[85., 147.], [85., 133.], [93., 133.]],
            ],
        );
        // A separate low arc keeps the tip rounded and the tail thick as the
        // cat curls up. Flattening the upright contour pinches it to a point.
        if r.nap > 0. {
            let tip = 133. + (r.age * 1.5).sin() * 2.;
            let tucked = curve(
                [93., 132.],
                &[
                    [[124., 144.], [137., 139.], [144., tip - 4.]],
                    [[151., tip - 14.], [165., tip - 7.], [157., tip + 4.]],
                    [[148., 151.], [125., 154.], [93., 148.]],
                    [[85., 147.], [85., 133.], [93., 132.]],
                ],
            );
            for (point, rest) in tail.iter_mut().zip(tucked) {
                for (v, target) in point.iter_mut().zip(rest) {
                    *v += (target - *v) * r.nap;
                }
            }
        }
        // Fold behind the torso on a turn and curl along the floor for sleep.
        let flip = (1. + r.side) * 0.5;
        for [x, y] in &mut tail {
            let t = ((*x - 93.) / 66.).clamp(0., 1.);
            *x += (180. - 2. * *x) * flip;
            *y += -t * walk * (15. + 6. * r.phase.sin()) + t * 25. * r.held;
        }
        if flip > 0.5 {
            tail.reverse();
        }
        f.part(INK, tail);
        let leg = |f: &mut Self, front: bool, near: bool| {
            let side = if front { 1. } else { -1. };
            let sign = if near { 1. } else { -1. };
            let stride = r.phase + if near == front { 0. } else { TAU * 0.5 };
            let attach = [hip[0] + side * r.side * 22., hip[1] + 2.];
            let paw = [
                attach[0] + r.side * (sign * 6. + 14. * stride.cos()),
                145. - 11. * stride.sin().max(0.),
            ];
            let joint = [
                0.5 * (attach[0] + paw[0]) + 6. * side * r.side,
                (attach[1] + paw[1]) * 0.5,
            ];
            let fur = if near { FUR } else { 0x10101b };
            let width = (8. * walk).max(0.4);
            f.part(fur, bone(attach, joint, width + 1.));
            f.part(fur, bone(joint, paw, width));
            f.part(
                fur,
                oval(paw[0] + r.side * 2., paw[1], 10. * walk, 7.5 * walk),
            );
        };
        if walk > 0.1 {
            leg(&mut f, false, false);
            leg(&mut f, true, false);
        }
        f.part(
            INK,
            oval(
                hip[0],
                hip[1],
                35. + walk * 13. + r.nap * 12. + r.squat * 4.,
                31. + breath - r.nap * 7. - r.squat * 3.,
            ),
        );
        if walk > 0.1 {
            leg(&mut f, false, true);
            leg(&mut f, true, true);
        }
        let reach = r.held + r.air * 0.45;
        if walk < 0.94 {
            for side in [-1., 1.] {
                let bat = if side * r.side > 0. { r.bat } else { 0. };
                let center = [
                    hip[0] + side * (15. + r.stretch * 11. + bat * 37. + reach * 3.),
                    145. + 7. * reach - 22. * bat,
                ];
                let size = 1. - walk;
                if bat > 0.01 || r.stretch > 0.1 || reach > 0.01 {
                    f.part(
                        FUR,
                        bone([hip[0] + side * 14., hip[1] + 5.], center, 8.5 * size),
                    );
                }
                f.part(
                    FUR,
                    oval(
                        center[0],
                        center[1],
                        (11.5 - reach * 2.) * size,
                        (7.5 + reach * 7.) * size,
                    ),
                );
                for offset in [-2.5, 2.5] {
                    f.detail(
                        LIGHT,
                        oval(
                            center[0] + offset * size,
                            center[1] + (4. + reach * 5.) * size,
                            1. * size,
                            2.1 * size,
                        ),
                    );
                }
            }
        }

        // A small moon on the chest disappears behind the chin when curled up.
        if walk < 0.4 && r.nap < 0.1 && r.stretch < 0.2 {
            let y = hip[1] + 2. + breath;
            f.detail(0x9193b4, oval(82., y, 6., 5.));
            f.detail(INK, oval(84., y - 2., 5.8, 4.8));
        }
        let head = [
            82. + 8. * walk + walk * r.side * 26. + r.head[0] * 4. - r.nap * 3.,
            76. + 1.4 * breath + 15. * walk - 4. * bounce
                + 37. * r.nap
                + 23. * r.stretch
                + 13. * r.squat
                - 5. * r.held
                + r.head[1] * 2.
                - r.happy * 2.,
        ];
        let tilt = r.head[0] * 0.085 + r.happy * 0.08 * (r.age * 5.).sin() + walk * r.side * 0.035;
        let scale = [
            1. - 0.12 * walk + 0.05 * r.squat,
            1. - 0.12 * walk - 0.23 * r.nap - 0.1 * r.squat,
        ];
        let head_index = f.parts.len();
        let detail_index = f.details.len();
        f.face(r);
        for shape in f.parts[head_index..]
            .iter_mut()
            .chain(&mut f.details[detail_index..])
        {
            bend(&mut shape.points, [82., 76.], head, scale, tilt);
        }
        if rolling > 0. {
            for shape in f.parts.iter_mut().chain(&mut f.details) {
                bend(
                    &mut shape.points,
                    [90., 90.],
                    [90., 90. + rolling * 6.],
                    [1. - rolling * 0.18; 2],
                    r.roll,
                );
            }
        }
        if rolling > 0. {
            // Keep the changing support point on the ground during a roll.
            let bottom = f
                .parts
                .iter()
                .flat_map(|s| &s.points)
                .map(|p| p[1])
                .fold(0f32, f32::max);
            for part in f.parts.iter_mut().chain(&mut f.details) {
                for p in &mut part.points {
                    p[1] += 152.5 - bottom;
                }
            }
        }
        f
    }

    fn face(&mut self, r: &Rig) {
        let twitch = ((r.age.rem_euclid(5.6) - 3.4).abs() * 6.).min(1.);
        let curl = (1. - twitch) * 5. + r.air * 4.;
        self.part(
            FUR,
            curve(
                [37., 68.],
                &[
                    [
                        [36., 56.],
                        [35. - curl, 28. + curl],
                        [41. - curl, 26. + curl],
                    ],
                    [[46. - curl, 24. + curl], [58., 36.], [64., 42.]],
                    [[74., 39.], [90., 39.], [100., 42.]],
                    [[106., 36.], [118., 24.], [123., 26.]],
                    [[129., 28.], [128., 56.], [127., 68.]],
                    [[139., 101.], [113., 111.], [82., 111.]],
                    [[51., 111.], [25., 101.], [37., 68.]],
                ],
            ),
        );
        let blink = ((r.age.rem_euclid(4.4) - 2.2).abs() * 10.).min(1.);
        let open = (blink * (1. - r.nap) * (1. - r.happy)).max(0.05);
        let look = r.head[0] * 3.5 + r.side * r.walking * 7.;
        for side in [-1., 1.] {
            let x = 82. + look + 21. * side;
            let u = 82. + 39. * side;
            self.detail(
                0xaa637d,
                curve(
                    [u, 37.],
                    &[
                        [[u + side * 2., 38.], [u + side * 2., 53.], [u + side, 56.]],
                        [
                            [u - side * 2., 52.],
                            [u - side * 8., 48.],
                            [u - side * 12., 47.],
                        ],
                        [[u - side * 9., 43.], [u - side * 3., 37.], [u, 37.]],
                    ],
                ),
            );
            if open < 0.26 {
                let lift = r.happy * 5. - r.nap * 4.;
                self.detail(
                    0xf4d6ac,
                    curve(
                        [x - 9., 78.],
                        &[
                            [[x - 5., 76. - lift], [x + 5., 76. - lift], [x + 9., 78.]],
                            [[x + 5., 80. - lift], [x - 5., 80. - lift], [x - 9., 78.]],
                        ],
                    ),
                );
            } else {
                self.detail(
                    if r.golden { 0xffbf42 } else { 0x70e4c4 },
                    oval(x, 77., 11., 13. * open),
                );
                let pupil = [x - side * 1. + r.eyes[0] * 3., 77. + r.eyes[1] * 2. * open];
                self.detail(
                    0x0d0e17,
                    oval(pupil[0], pupil[1], 5.6 + r.held * 1.4, 10. * open),
                );
                self.detail(
                    0xfffdf5,
                    oval(pupil[0] - 2., pupil[1] - 4.8 * open, 2., 2. * open),
                );
                self.detail(
                    0xffe2aa,
                    oval(pupil[0] + 2., pupil[1] + 4.5 * open, 0.85, 0.85 * open),
                );
            }
            self.detail(
                if r.happy > 0.4 { 0xcd7586 } else { LIGHT },
                oval(82. + side * 35. + look * 0.4, 91., 4.5, 1.75),
            );
        }
        let x = 82. + look;
        self.detail(
            0xf4a4a1,
            curve(
                [x - 3.8, 89.],
                &[
                    [[x - 4., 87.], [x + 4., 87.], [x + 3.8, 89.]],
                    [[x + 3., 90.], [x + 1., 92.], [x, 92.]],
                    [[x - 1., 92.], [x - 3., 90.], [x - 3.8, 89.]],
                ],
            ),
        );
        if r.mew > 0.08 {
            self.detail(0x0e0d19, oval(x, 96. + r.mew, 5.5, 5.5 * r.mew));
            self.detail(0xde839d, oval(x, 96. + r.mew * 4., 3.7, r.mew * 2.));
        } else {
            for side in [-1., 1.] {
                self.detail(
                    0xb3a5b8,
                    curve(
                        [x, 93.],
                        &[
                            [
                                [x + 2. * side, 96.],
                                [x + 5. * side, 96.],
                                [x + 7. * side, 93.],
                            ],
                            [[x + 6. * side, 98.], [x + side, 98.], [x, 94.]],
                        ],
                    ),
                );
            }
        }
    }
}

/// The silhouettes all wind clockwise in screen space. GDI's non-zero fill
/// rule then takes their union, even where head, paws and body overlap.
#[derive(PartialEq)]
pub struct Mask {
    pub points: Vec<[i32; 2]>,
    pub counts: Vec<i32>,
}

impl Mask {
    pub fn new(frame: &Frame, scale: f32) -> Self {
        let mut points = Vec::new();
        let mut counts = Vec::new();
        for shape in &frame.parts {
            let path = &shape.points;
            let n = path.len();
            counts.push(n as i32);
            for (i, &[x, y]) in path.iter().enumerate() {
                let [ax, ay] = path[(i + n - 1) % n];
                let [bx, by] = path[(i + 1) % n];
                let (dx, dy) = (bx - ax, by - ay);
                let k = (RIM * scale + 0.5) / dx.hypot(dy).max(0.001);
                points.push([
                    (x * scale + dy * k).round() as i32,
                    (y * scale - dx * k).round() as i32,
                ]);
            }
        }
        Self { points, counts }
    }
}

impl Frame {
    pub fn yarn(angle: f32) -> Self {
        let mut f = Self {
            parts: Vec::new(),
            details: Vec::new(),
        };
        f.part(0xfff8ea, oval(90., 90., 87., 87.));
        f.detail(0xad315c, oval(90., 90., 80., 80.));
        f.detail(0xf66471, oval(85., 82., 72., 71.));
        for y in [-42., -18., 6., 30.] {
            let d: f32 = y;
            let extent = (66f32.powi(2) - d.powi(2)).sqrt();
            let (l, h) = (90. - extent, 90. + extent);
            let path = curve(
                [l, 90. + y],
                &[
                    [[l + 14., 112. + y], [h - 14., 112. + y], [h, 90. + y]],
                    [[h - 18., 101. + y], [l + 18., 101. + y], [l, 90. + y]],
                ],
            );
            f.detail(0xb83155, path);
        }
        let mut sash = curve(
            [39., 37.],
            &[
                [[66., 17.], [82., 9.], [111., 16.]],
                [[145., 42.], [147., 124.], [112., 157.]],
                [[98., 165.], [78., 164.], [62., 154.]],
                [[87., 102.], [74., 70.], [39., 37.]],
            ],
        );
        bend(&mut sash, [90., 90.], [90., 90.], [1., 1.], 0.84);
        f.detail(0xe34870, sash);
        for i in 0..3 {
            let x = 55. + i as f32 * 21.;
            let mut path = curve(
                [x, 29.],
                &[
                    [[x + 46., 64.], [x + 40., 114.], [x + 16., 147.]],
                    [[x + 25., 112.], [x + 31., 61.], [x, 29.]],
                ],
            );
            bend(&mut path, [90., 90.], [90., 90.], [1., 1.], 0.84);
            f.detail(0xffa495, path);
        }
        for s in &mut f.details {
            bend(&mut s.points, [90., 90.], [90., 90.], [1., 1.], angle);
        }
        f
    }

    pub fn heart() -> Self {
        let mut f = Self {
            parts: Vec::new(),
            details: Vec::new(),
        };
        let mut heart = curve(
            [90., 51.],
            &[
                [[126., -6.], [202., 47.], [157., 103.]],
                [[140., 124.], [105., 151.], [90., 160.]],
                [[75., 151.], [40., 124.], [23., 103.]],
                [[-22., 47.], [54., -6.], [90., 51.]],
            ],
        );
        f.part(0xfff9ee, heart.clone());
        bend(&mut heart, [90., 90.], [90., 90.], [0.86, 0.86], 0.);
        f.detail(0xf45a80, heart);
        f.detail(0xffc2ba, oval(52., 64., 10., 12.));
        f
    }

    pub fn dream() -> Self {
        let mut f = Self {
            parts: Vec::new(),
            details: Vec::new(),
        };
        for (x, y, k) in [(104., 24., 55.), (20., 98., 38.)] {
            let [a, b, c, d] = [[x, y], [x + k, y], [x, y + k], [x + k, y + k]];
            for (from, to) in [(a, b), (b, c), (c, d)] {
                f.part(0xfff8ea, bone(from, to, 14.));
                f.detail(0x494c83, bone(from, to, 9.));
            }
        }
        f
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_parts_wind_clockwise_and_fit() {
        for i in 0..160 {
            let frame = Frame::sample(i as f32 / 30., true, i % 2 == 0);
            for shape in &frame.parts {
                let points = &shape.points;
                let area = points
                    .iter()
                    .zip(points.iter().cycle().skip(1))
                    .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
                    .sum::<f32>();
                assert!(area > 0.);
            }
            for scale in [1., 1.25, 1.5, 2.] {
                let mask = Mask::new(&frame, scale);
                assert_eq!(mask.points.len() as i32, mask.counts.iter().sum::<i32>());
                assert!(
                    mask.points
                        .iter()
                        .flatten()
                        .all(|&c| c > 0 && c < (SIDE * scale) as i32)
                );
            }
        }
    }

    #[test]
    fn only_silhouette_changes_invalidate_the_region() {
        let a = Mask::new(&Frame::sample(0., true, false), 1.);
        assert!(a == Mask::new(&Frame::sample(0., false, false), 1.));
        assert!(a != Mask::new(&Frame::sample(1., true, false), 1.));
        assert!(a != Mask::new(&Frame::sample(0., true, false), 1.5));
    }
    #[test]
    fn extreme_poses_fit_the_window() {
        for i in 0..=180 {
            let t = i as f32 * TAU / 180.;
            let mut rig = Rig {
                age: t,
                phase: t,
                head: [t.sin(), t.cos()],
                eyes: [t.sin(), t.cos()],
                ..Default::default()
            };
            for action in 0..10 {
                rig.walking = if action == 0 || action == 1 { 1. } else { 0. };
                rig.side = if action % 2 == 0 { 1. } else { -1. };
                rig.held = if action == 2 { 1. } else { 0. };
                rig.stretch = if action == 3 { 1. } else { 0. };
                rig.nap = if action == 4 { 1. } else { 0. };
                rig.roll = if action == 5 { t } else { 0. };
                rig.bat = if action == 6 || action == 7 { 1. } else { 0. };
                rig.squat = if action == 8 { 1. } else { 0. };
                let f = Frame::pose(&rig);
                for p in f.parts.iter().flat_map(|s| &s.points) {
                    assert!(
                        p.iter().all(|v| *v > RIM && *v < SIDE - RIM),
                        "pose {action}, frame {i} at {p:?}"
                    );
                }
            }
        }
    }
}
