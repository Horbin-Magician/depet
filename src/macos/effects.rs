//! Draw above the original premultiplied frame. Preserve its silhouette for
//! hit testing so text, hearts, and other decorations never consume clicks.
use depet::{
    behavior::{Action, Trick},
    model::{Reaction, Stroke},
    timer::NOTICE_SECONDS,
};
use std::ffi::{CString, c_char};

unsafe extern "C" {
    fn depet_effect(
        pixels: *mut u8,
        side: u32,
        transform: *const f32,
        kind: i32,
        time: f32,
        label: *const c_char,
        strokes: *const Stroke,
    ) -> bool;
}

pub struct Effects;

impl Effects {
    pub fn new() -> Option<Self> {
        Some(Self)
    }

    pub fn paint(
        &self,
        r: Reaction,
        side: u32,
        body: &mut [u8],
        original: &mut Vec<u8>,
        _: [usize; 4],
    ) -> Option<()> {
        if !(1..=4096).contains(&side) || body.len() != (side * side * 4) as usize {
            return None;
        }
        let strokes = r.strokes();
        let (kind, time, text) = if let Some(n) = r.notice {
            let alpha = (n.age / 0.18)
                .min((NOTICE_SECONDS - n.age) / 0.38)
                .clamp(0., 1.);
            (0, alpha, n.cue.label())
        } else {
            match r.action {
                Action::Meow | Action::Dog(Trick::Bark) => (1, r.t, r.appearance.call()),
                Action::Sleep if r.t > 1.2 => (2, r.t, "Z"),
                Action::Purr => (3, r.t, ""),
                Action::Dog(Trick::Wag) => (5, r.t, ""),
                _ if strokes.is_some() => (6, r.t, ""),
                Action::Bat if (0.09..0.39).contains(&r.t) => (4, r.t, ""),
                _ => return None,
            }
        };
        let text = CString::new(text).ok()?;
        let transform = [
            r.scale,
            r.origin[0],
            r.origin[1],
            r.head_x,
            r.ear_y,
            r.anchor[0],
            r.anchor[1],
            r.heading,
        ];
        original.clear();
        original.extend_from_slice(body);
        unsafe {
            depet_effect(
                body.as_mut_ptr(),
                side,
                transform.as_ptr(),
                kind,
                time,
                text.as_ptr(),
                strokes.as_ref().map_or(std::ptr::null(), |s| s.as_ptr()),
            )
        }
        .then_some(())
    }
}

#[test]
fn reminder_preserves_the_pre_composite_hit_mask() {
    use depet::{
        model::{Model, Renderer, SurfaceBuffer},
        rig::Rig,
        timer::{Cue, Notice},
    };
    let mut model = Model::default();
    let mut rig = Rig::still(Action::Loaf, 1.4, -2.3);
    let mut renderer = Renderer::new().unwrap();
    let mut surface = SurfaceBuffer::default();
    let mut mask = Vec::new();
    for cue in Cue::ALL {
        rig.notice = Some(Notice { cue, age: 1. });
        model.kitten(&rig, 0.);
        let mut body = renderer
            .draw_premultiplied(&mut surface, &model, 360)
            .unwrap();
        let before = body.clone();
        Effects
            .paint(
                model.reaction(360).unwrap(),
                360,
                &mut body,
                &mut mask,
                surface.bounds(),
            )
            .unwrap();
        assert_eq!(mask, before);
        assert!(
            body.as_chunks::<4>()
                .0
                .iter()
                .zip(mask.as_chunks::<4>().0.iter())
                .filter(|(p, q)| p[3] > 180 && q[3] == 0)
                .count()
                > 1000
        );
    }
}
