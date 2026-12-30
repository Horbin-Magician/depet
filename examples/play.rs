//! Export a short, silent demonstration using the real pet, toy physics and
//! D3D renderer. Only the user's hand moving the toy is scripted.
//! cargo run --release --locked --example play -- target/play.gif
//! cargo run --release --locked --example play -- target/fetch.gif --westie
use depet::{
    behavior::{Action, Pet},
    config::{Appearance, Mode, Settings},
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
    let dog = std::env::args_os().any(|arg| arg == "--westie");
    let mut pet = Pet::new(world, if dog { 308. } else { 268. }, Mode::Stay, 123);
    let s = Settings {
        appearance: if dog {
            Appearance::Westie
        } else {
            Appearance::Midnight
        },
        mode: Mode::Stay,
        ..Default::default()
    };
    let mut rig = Rig::still(Action::Watch, 0., -0.8).with_appearance(s.appearance);
    let mut renderer = Renderer::new()?;
    let mut body = SurfaceBuffer::default();
    let mut toy = SurfaceBuffer::default();
    let mut model = Model::default();
    let backdrop = RgbaImage::from_fn(px(WIDTH) as u32, px(HEIGHT) as u32, |_, y| {
        Rgba(match (dog, i64::from(y) < px(FLOOR)) {
            (true, true) => [53, 74, 83, 255],
            (true, false) => [63, 85, 95, 255],
            (false, true) => [233, 235, 241, 255],
            (false, false) => [222, 225, 233, 255],
        })
    });
    let step = 1. / 60.;
    for i in -90..if dog { 438 } else { 540 } {
        let time = i as f32 * step;
        match (i, dog) {
            (18, true) => pet.throw_ball(245., 77., [-189., 137.]),
            (18, false) | (384, _) => pet.toggle_ball(),
            (210, false) => pet.throw_ball(135., 4., [0., 0.]),
            _ => {}
        }
        if !dog && (18..210).contains(&i) {
            let t = (time - 0.3) / 3.2;
            let high = (PI * t).sin().max(0.);
            pet.grip_ball(Some([
                135. + high * (70. + 12. * (t * PI * 4.).sin()),
                4. + high * 89.,
            ]));
        }
        pet.tick(step, &s, None);
        rig.update(&pet, step);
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
            px(pet.body.x - SIDE * 0.5),
            px(FLOOR - pet.body.y - FOOT),
        );
        if let Some(ball) = pet.ball.filter(|_| !pet.carrying()) {
            model.yarn(pet.spin);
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
