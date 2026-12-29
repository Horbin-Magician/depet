use super::*;
use crate::behavior::Action;
use std::f32::consts::PI;

#[test]
fn midnight_poses_keep_the_complete_skeleton_and_depth() {
    let mut m = Model::default();
    for a in [
        Action::Watch,
        Action::Sit,
        Action::Walk,
        Action::Run,
        Action::Held,
        Action::Sleep,
        Action::Roll,
        Action::Stretch,
        Action::Purr,
        Action::Bat,
    ] {
        let rig = Rig::still(a, 0.6, -2.3);
        for orbit in [0., PI * 0.5, PI, PI * 1.5] {
            m.kitten(&rig, orbit);
            let bones = &m.cat.prims;
            assert_eq!(bones.len(), 37);
            let mut near = f32::NEG_INFINITY;
            let mut far = f32::INFINITY;
            for p in bones {
                for [x, y, z, r] in [p.a, p.b] {
                    assert!(x - r > 0. && x + r < 250. && y - r > 0. && y + r < 250.);
                    assert!(r > 0.);
                    near = near.max(z + r);
                    far = far.min(z - r);
                }
            }
            assert!(near - far > 30.);
        }
    }
}

#[test]
fn props_have_depth_and_stay_inside_the_canvas() {
    let check = |m: &Model| {
        assert!(m.cat.prims.is_empty());
        assert_eq!(m.mesh.indices.len() % 3, 0);
        assert!(
            m.mesh
                .indices
                .iter()
                .all(|i| (*i as usize) < m.mesh.vertices.len())
        );
        let mut near = f32::NEG_INFINITY;
        let mut far = f32::INFINITY;
        for v in &m.mesh.vertices {
            let [x, y, z] = v.pos;
            assert!(x.abs().max(y.abs()) + m.params.placement[3] <= 90.);
            assert!(Vec3::from_array(v.normal).is_normalized());
            near = near.max(z);
            far = far.min(z);
        }
        assert!(near - far > 12.);
    };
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
fn depth_occludes_eyes_and_transparency_survives_resize() {
    let mut gpu = Renderer::software().expect("Windows WARP");
    let mut buffer = SurfaceBuffer::default();
    let mut m = Model::default();
    let mut draw = |angle, side| {
        m.kitten(&Rig::default(), angle);
        let bgra = gpu.draw(&mut buffer, &m, side).unwrap();
        assert_eq!(bgra.len(), (side * side * 4) as usize);
        assert_eq!(bgra[3], 0);
        bgra.as_chunks::<4>()
            .0
            .iter()
            .filter(|[b, g, r, a]| *a > 200 && *r > 160 && *g > 90 && *b < 105)
            .count()
    };
    assert!(draw(0.48, 360) > 0);
    assert_eq!(draw(0.48 + PI, 360), 0);
    assert!(draw(0.48, 225) > 0);
}
