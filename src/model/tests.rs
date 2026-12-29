use super::*;
use std::f32::consts::{PI, TAU};

#[test]
fn paw_plants_without_skidding_through_the_stride_boundary() {
    use super::kitten::stride;
    use crate::behavior::STRIDE;
    for run in [0., 0.5, 1.] {
        for step in 0..=64 {
            let travel = step as f32 * STRIDE / 128.;
            let phase = PI + travel * TAU / STRIDE;
            let (z, height) = stride(phase, run);
            assert!((travel + z - STRIDE * 0.25).abs() < 0.001);
            assert!(height < 0.001);
        }
        assert!(stride(PI * 0.5, run).1 >= 11.);
        assert!((stride(TAU - 0.00001, run).0 - stride(0., run).0).abs() < 0.001);
    }
}

fn check(m: &Model) {
    assert!(m.triangles() > 100);
    assert_eq!(m.mesh.indices.len() % 3, 0);
    assert!(
        m.mesh
            .indices
            .iter()
            .all(|&i| (i as usize) < m.mesh.vertices.len())
    );
    let [x, y, scale, edge] = m.params.placement;
    assert!(scale > 0.7 && scale <= 1.);
    let mut closest = f32::NEG_INFINITY;
    let mut farthest = f32::INFINITY;
    for v in &m.mesh.vertices {
        let p = Vec3::from_array(v.pos);
        let n = Vec3::from_array(v.normal);
        assert!(p.is_finite() && n.is_normalized());
        let u = x + scale * p.x;
        let v = y + scale * p.y;
        assert!(
            u.abs() + edge <= SIDE * 0.5 + 0.01 && v.abs() + edge <= SIDE * 0.5 + 0.01,
            "{p:?} -> {u}, {v}"
        );
        closest = closest.max(p.z);
        farthest = farthest.min(p.z);
    }
    assert!(closest - farthest > 12.);
}

#[test]
fn articulated_poses_fit_every_quarter_turn() {
    let mut m = Model::default();
    for i in 0..48 {
        let angle = TAU * i as f32 / 48.;
        let mut r = Rig {
            age: angle,
            side: if i % 2 == 0 { -1. } else { 1. },
            phase: angle,
            head: [angle.sin(), angle.cos()],
            ..Default::default()
        };
        match i % 8 {
            0 => {
                r.walking = 1.;
                r.running = 1.
            }
            1 => r.held = 1.,
            2 => r.stretch = 1.,
            3 => r.nap = 1.,
            4 => r.roll = angle,
            5 => r.air = 1.,
            6 => r.bat = 1.,
            _ => r.squat = 1.,
        }
        for orbit in [0., PI * 0.5, PI, PI * 1.5] {
            m.kitten(&r, orbit);
            check(&m);
        }
    }
}

#[test]
fn props_have_depth_and_stay_inside_the_canvas() {
    let mut m = Model::default();
    for t in [0., 0.73, 1.82] {
        m.heart(t);
        check(&m);
        m.yarn(t);
        check(&m);
    }
    m.dream();
    check(&m);
}

#[test]
fn turning_exposes_the_other_side_of_the_head() {
    let mut m = Model::default();
    let mut eye_depth = |angle| {
        m.kitten(&Rig::default(), angle);
        let eyes = m
            .mesh
            .vertices
            .iter()
            .filter(|v| v.material == Surface::Eye as u32 as f32);
        let count = eyes.clone().count();
        eyes.map(|v| v.pos[2] - m.params.head[2]).sum::<f32>() / count as f32
    };
    assert!(eye_depth(0.) > 20.);
    assert!(eye_depth(PI) < -20.);
}

#[test]
fn depth_occludes_eyes_and_transparency_survives_resize() {
    let mut gpu = Renderer::software().expect("Windows WARP");
    let mut buffer = SurfaceBuffer::default();
    let mut m = Model::default();
    let mut draw = |angle, side| {
        m.kitten(&Rig::default(), angle);
        let bgra = gpu.draw(&mut buffer, &m, side).unwrap();
        assert_eq!(bgra.len(), (side * side * 4) as usize);
        assert_eq!(bgra[3], 0);
        assert_eq!(bgra[((side / 2 * side + side / 2) * 4 + 3) as usize], 255);
        bgra.as_chunks::<4>()
            .0
            .iter()
            .filter(|[b, g, r, a]| *a > 200 && *r > 190 && *g > 90 && *b < 105)
            .count()
    };
    assert!(draw(0.48, 180) > 70);
    assert_eq!(draw(0.48 + PI, 360), 0);
    assert!(draw(0.48, 225) > 100);
}
