//! Unit sphere shared by every yarn frame. The vertex shader applies spin.
use std::f32::consts::{FRAC_PI_2, PI, TAU};

const STEPS: u16 = 20;
const RING: u16 = STEPS * 2;

pub(super) fn sphere() -> (Vec<[f32; 3]>, Vec<u16>) {
    let mut vertices = Vec::with_capacity(((STEPS + 1) * RING) as usize);
    let mut indices = Vec::with_capacity((6 * STEPS * RING) as usize);
    for i in 0..=STEPS {
        let (y, radius) = (PI * i as f32 / STEPS as f32 - FRAC_PI_2).sin_cos();
        for j in 0..RING {
            let (s, c) = (TAU * j as f32 / RING as f32).sin_cos();
            vertices.push([s * radius, y, c * radius]);
            if i < STEPS {
                let a = i * RING + j;
                let b = i * RING + (j + 1) % RING;
                indices.extend_from_slice(&[a, b, a + RING, b, b + RING, a + RING]);
            }
        }
    }
    (vertices, indices)
}
