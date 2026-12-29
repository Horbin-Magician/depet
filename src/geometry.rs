//! Original, temporary P0b character. One set of contours drives paint and hit testing.
use std::f32::consts::TAU;

pub const SIDE: f32 = 180.;
pub const RIM: f32 = 1.8;
pub type Pt = [f32; 2];
pub type Contour = Vec<Pt>;

const INK: u32 = 0x171723;
const FUR: u32 = 0x232335;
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

impl Frame {
    pub fn sample(seconds: f32, golden: bool, held: bool) -> Self {
        let breath = (seconds * 2.3).sin();
        let wave = (seconds * 2.).sin();
        let (tx, ty) = (148. + wave * 15., 85. + 9. * (seconds * 2. + 0.5).cos());
        let y = 1.4 * breath;
        let mut parts = Vec::with_capacity(5);
        let mut part = |color, points| parts.push(Shape { color, points });

        // Curled tail. The tip can pass through transparent areas of the window.
        part(
            INK,
            curve(
                [93., 133.],
                &[
                    [[139., 137.], [tx - 18., ty + 25.], [tx - 7., ty - 3.]],
                    [[tx - 3., ty - 13.], [tx + 11., ty - 7.], [tx + 7., ty + 4.]],
                    [[tx - 4., ty + 32.], [156., 156.], [93., 148.]],
                    [[85., 147.], [85., 133.], [93., 133.]],
                ],
            ),
        );
        part(INK, oval(82., 119., 35., 31. + breath));
        for x in [67., 97.] {
            part(
                FUR,
                if held {
                    oval(x, 152., 9., 15.)
                } else {
                    oval(x, 145., 11.5, 7.5)
                },
            );
        }
        part(
            FUR,
            curve(
                [37., 68. + y],
                &[
                    [[36., 56. + y], [35., 28. + y], [41., 26. + y]],
                    [[46., 24. + y], [58., 36. + y], [64., 42. + y]],
                    [[74., 39. + y], [90., 39. + y], [100., 42. + y]],
                    [[106., 36. + y], [118., 24. + y], [123., 26. + y]],
                    [[129., 28. + y], [128., 56. + y], [127., 68. + y]],
                    [[139., 101. + y], [113., 111. + y], [82., 111. + y]],
                    [[51., 111. + y], [25., 101. + y], [37., 68. + y]],
                ],
            ),
        );

        let mut details = Vec::new();
        let mut detail = |color, points| details.push(Shape { color, points });
        let open = ((seconds.rem_euclid(4.4) - 2.2).abs() * 10.).clamp(0.07, 1.);
        for side in [-1., 1.] {
            let x = 82. + 21. * side;
            let u = 82. + 39. * side;
            detail(
                0x986079,
                curve(
                    [u, 36. + y],
                    &[
                        [
                            [u + side * 2., 38. + y],
                            [u + side * 2., 53. + y],
                            [u + side, 56. + y],
                        ],
                        [
                            [u - side * 2., 52. + y],
                            [u - side * 8., 48. + y],
                            [u - side * 12., 47. + y],
                        ],
                        [
                            [u - side * 9., 43. + y],
                            [u - side * 3., 37. + y],
                            [u, 36. + y],
                        ],
                    ],
                ),
            );
            detail(
                if golden { 0xffbf42 } else { 0x70e4c4 },
                oval(x, 77. + y, 11., 13. * open),
            );
            if open > 0.3 {
                detail(
                    0x10101a,
                    oval(
                        x - side * 1.5,
                        77. + y,
                        if held { 7.8 } else { 5.3 },
                        10. * open,
                    ),
                );
                detail(
                    0xfffdf5,
                    oval(x - side * 1.5 - 2., 77. + y - 5. * open, 2., 2. * open),
                );
            }
            detail(LIGHT, oval(82. + side * 36., 91. + y, 4., 1.7));
            for offset in [-2.5, 2.5] {
                detail(
                    LIGHT,
                    oval(
                        82. + side * 15. + offset,
                        if held { 161. } else { 149. },
                        1.,
                        2.1,
                    ),
                );
            }
        }
        detail(
            0xf4a4a1,
            curve(
                [78., 89. + y],
                &[
                    [[78., 87. + y], [86., 87. + y], [86., 89. + y]],
                    [[86., 90. + y], [83., 93. + y], [82., 93. + y]],
                    [[81., 93. + y], [78., 90. + y], [78., 89. + y]],
                ],
            ),
        );
        detail(LIGHT, oval(82., 122. + y, 11., 4.));
        Self { parts, details }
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
}
