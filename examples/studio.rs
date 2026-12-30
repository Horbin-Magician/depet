//! Make the packaged ICO, a transparent character card and an optional orbit.
//! cargo run --release --example studio -- target/midnight --turn
//! Add --westie to turn the Westie in its raised-paw preview pose.
//! Add --views for an eight-angle Westie reference sheet.
use depet::{
    behavior::Action,
    config::Appearance,
    model::{Model, Renderer, SurfaceBuffer},
    rig::Rig,
};
use image::{
    Delay, ExtendedColorType, Frame, Rgba, RgbaImage,
    codecs::{
        gif::{GifEncoder, Repeat},
        ico::{IcoEncoder, IcoFrame},
    },
    imageops::overlay,
};
use std::{f32::consts::TAU, fs::File, io::BufWriter, path::PathBuf};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn main() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    std::fs::create_dir_all(&dir)?;
    let mut gpu = if std::env::args_os().any(|a| a == "--warp") {
        Renderer::software()?
    } else {
        Renderer::new()?
    };
    let mut surface = SurfaceBuffer::default();
    let mut cat = Model::default();
    let mut render = |model: &Model, side: u32| -> Result<RgbaImage> {
        let mut bgra = gpu.draw(&mut surface, model, side)?;
        for c in bgra.as_chunks_mut::<4>().0 {
            c.swap(0, 2);
        }
        Ok(RgbaImage::from_raw(side, side, bgra).expect("packed BGRA"))
    };
    // Still.Head computes stroke coverage in device pixels. Render each size
    // directly so the tiny tray icon keeps the same eye and outline weights.
    cat.portrait();
    if std::env::args_os().any(|a| a == "--iconset") {
        for points in [16, 32, 128, 256, 512] {
            for (scale, suffix) in [(1, ""), (2, "@2x")] {
                let name = format!("icon_{points}x{points}{suffix}.png");
                render(&cat, points * scale)?.save(dir.join(name))?;
            }
        }
        return Ok(());
    }
    let mut frames = Vec::new();
    for side in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
        let rgba = render(&cat, side)?;
        frames.push(IcoFrame::as_png(
            &rgba,
            side,
            side,
            ExtendedColorType::Rgba8,
        )?);
    }
    IcoEncoder::new(File::create(dir.join("depet.ico"))?).encode_images(&frames)?;
    cat.card();
    render(&cat, 434)?.save(dir.join("midnight.png"))?;
    cat.thumbnail(Appearance::Westie, 0.);
    render(&cat, 434)?.save(dir.join("westie.png"))?;
    if std::env::args_os().any(|a| a == "--views") {
        // Align the head with the spine. This gives true front, side and
        // back views, unlike the tilted greeting on the preference card.
        let dog = Rig::still(Action::Watch, 0., -TAU / 4.).with_appearance(Appearance::Westie);
        let mut sheet = RgbaImage::from_fn(1728, 808, |_, y| {
            let t = (y % 404) as f32 / 404.;
            let light = 1. - (2. * t - 1.).powi(2);
            Rgba([
                (37. + 20. * light) as u8,
                (58. + 21. * light) as u8,
                (67. + 19. * light) as u8,
                255,
            ])
        });
        for i in 0..8 {
            cat.studio(&dog, TAU * i as f32 / 8.);
            let view = render(&cat, 556)?;
            // Keep the full soft shadow where it crosses a cell boundary.
            overlay(&mut sheet, &view, i % 4 * 432 - 62, i / 4 * 404 - 76);
        }
        sheet.save(dir.join("westie-views.png"))?;
    }
    if std::env::args_os().any(|a| a == "--turn") {
        let westie = std::env::args_os().any(|a| a == "--westie");
        let name = if westie {
            "westie-turn.gif"
        } else {
            "turn.gif"
        };
        let mut encoder =
            GifEncoder::new_with_speed(BufWriter::new(File::create(dir.join(name))?), 4);
        encoder.set_repeat(Repeat::Infinite)?;
        let side = 392;
        let background = if westie {
            [53, 71, 79, 255]
        } else {
            [232, 232, 232, 255]
        };
        let backdrop = RgbaImage::from_pixel(side, side, Rgba(background));
        // A fixed standing pose lets the orbit show exactly what moves
        // behind the head. Hold at either end of the 3.2-second turn.
        let rig = Rig::still(Action::Watch, 0.3, -2.2);
        for i in 0..100 {
            let t = ((i as f32 - 10.) / 80.).clamp(0., 1.);
            let yaw = TAU * t * t * (3. - 2. * t);
            if westie {
                cat.thumbnail(Appearance::Westie, yaw);
            } else {
                cat.studio(&rig, yaw);
            }
            let mut frame = backdrop.clone();
            overlay(&mut frame, &render(&cat, side)?, 0, 0);
            encoder.encode_frame(Frame::from_parts(
                frame,
                0,
                0,
                Delay::from_numer_denom_ms(40, 1),
            ))?;
        }
    }
    Ok(())
}
