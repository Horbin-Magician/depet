//! Export a short, silent demonstration using the real pet, toy physics and
//! D3D renderer. Only the user's hand moving the toy is scripted.
//! cargo run --release --locked --example play -- target/play.gif
use depet::{
    behavior::{Action, Pet},
    config::{Mode, Settings},
    model::{FOOT, Model, Renderer, SIDE, SurfaceBuffer},
    physics::World,
    rig::Rig,
};
use image::{
    Delay, Frame, Rgba, RgbaImage,
    codecs::gif::{GifEncoder, Repeat},
    imageops::overlay,
};
use std::{f32::consts::PI, fs::File, io::BufWriter};

const SCALE: f32 = 1.75;
const FLOOR: f32 = 171.;
const WIDTH: f32 = 410.;
const HEIGHT: f32 = 192.;

fn px(x: f32) -> i64 {
    (x * SCALE).round() as i64
}

fn sprite(mut bgra: Vec<u8>, side: u32) -> RgbaImage {
    for pixel in bgra.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    RgbaImage::from_raw(side, side, bgra).unwrap()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).expect("GIF path");
    let mut gif = GifEncoder::new_with_speed(BufWriter::new(File::create(path)?), 8);
    gif.set_repeat(Repeat::Infinite)?;
    let world = World {
        width: WIDTH,
        height: HEIGHT,
    };
    let mut cat = Pet::new(world, 268., Mode::Stay, 123);
    let s = Settings {
        mode: Mode::Stay,
        ..Default::default()
    };
    let mut rig = Rig::still(Action::Watch, 0., -0.8);
    let mut renderer = Renderer::new()?;
    let mut body = SurfaceBuffer::default();
    let mut toy = SurfaceBuffer::default();
    let mut model = Model::default();
    let backdrop = RgbaImage::from_fn(px(WIDTH) as u32, px(HEIGHT) as u32, |_, y| {
        if i64::from(y) < px(FLOOR) {
            Rgba([233, 235, 241, 255])
        } else {
            Rgba([222, 225, 233, 255])
        }
    });
    let step = 1. / 60.;
    for i in -90..540 {
        let time = i as f32 * step;
        match i {
            18 => cat.toggle_ball(),
            210 => cat.throw_ball(135., 4., [0., 0.]),
            384 => cat.toggle_ball(),
            _ => {}
        }
        if (18..210).contains(&i) {
            let t = (time - 0.3) / 3.2;
            let high = (PI * t).sin().max(0.);
            cat.grip_ball(Some([
                135. + high * (70. + 12. * (t * PI * 4.).sin()),
                4. + high * 89.,
            ]));
        }
        cat.tick(step, &s, None);
        rig.update(&cat, step);
        if i < 0 || i % 3 != 0 {
            continue;
        }
        let mut frame = backdrop.clone();
        model.kitten(&rig, 0.);
        let n = px(SIDE) as u32;
        let pixels = sprite(renderer.draw(&mut body, &model, n)?, n);
        overlay(
            &mut frame,
            &pixels,
            px(cat.body.x - SIDE * 0.5),
            px(FLOOR - cat.body.y - FOOT),
        );
        if let Some(ball) = cat.ball {
            model.yarn(cat.spin);
            let n = px(34.) as u32;
            let pixels = sprite(renderer.draw(&mut toy, &model, n)?, n);
            overlay(
                &mut frame,
                &pixels,
                px(ball.x - 17.),
                px(FLOOR - ball.y - 34.),
            );
        }
        gif.encode_frame(Frame::from_parts(
            frame,
            0,
            0,
            Delay::from_numer_denom_ms(50, 1),
        ))?;
    }
    Ok(())
}
