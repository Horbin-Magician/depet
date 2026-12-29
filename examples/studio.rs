//! Export DePet's procedural model using the production D3D renderer, without
//! opening a window. Usage: cargo run --release --example studio -- target/studio --turn
use depet::{
    model::{Model, Renderer, SurfaceBuffer},
    rig::Rig,
};
use image::{
    Delay, ExtendedColorType, Frame, Rgba, RgbaImage,
    codecs::{
        gif::{GifEncoder, Repeat},
        ico::{IcoEncoder, IcoFrame},
    },
    imageops::{FilterType, overlay, resize},
};
use std::{
    f32::consts::{FRAC_PI_2, PI, TAU},
    fs::File,
    io::BufWriter,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

struct Studio {
    model: Model,
    gpu: Renderer,
    buffer: SurfaceBuffer,
}
impl Studio {
    fn draw(&mut self, side: u32) -> Result<RgbaImage> {
        let mut bytes = self.gpu.draw(&mut self.buffer, &self.model, side)?;
        for p in bytes.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        Ok(RgbaImage::from_raw(side, side, bytes).unwrap())
    }
    fn pose(&mut self, r: &Rig, yaw: f32, side: u32) -> Result<RgbaImage> {
        self.model.kitten(r, yaw);
        self.draw(side)
    }

    fn icon(&mut self, dir: &Path) -> Result<()> {
        self.model.portrait();
        let mut head = self.draw(512)?;
        head.save(dir.join("portrait.png"))?;
        // Resample premultiplied colours so transparent pixels do not blacken the rim.
        for p in head.pixels_mut() {
            let a = p[3] as u16;
            for c in &mut p.0[..3] {
                *c = ((u16::from(*c) * a + 127) / 255) as u8;
            }
        }
        let mut frames = Vec::new();
        for side in [16, 20, 24, 32, 40, 48, 64, 96, 128, 256] {
            let mut icon = resize(&head, side, side, FilterType::Lanczos3);
            for p in icon.pixels_mut() {
                let a = p[3] as u16;
                for c in &mut p.0[..3] {
                    *c = (u16::from(*c) * 255 + a / 2)
                        .checked_div(a)
                        .unwrap_or(0)
                        .min(255) as u8;
                }
            }
            if side == 24 {
                icon.save(dir.join("tray.png"))?;
            }
            frames.push(IcoFrame::as_png(
                &icon,
                side,
                side,
                ExtendedColorType::Rgba8,
            )?);
        }
        IcoEncoder::new(File::create(dir.join("depet.ico"))?).encode_images(&frames)?;
        Ok(())
    }

    fn turn(&mut self, dir: &Path) -> Result<()> {
        let mut encoder =
            GifEncoder::new_with_speed(BufWriter::new(File::create(dir.join("turn.gif"))?), 5);
        encoder.set_repeat(Repeat::Infinite)?;
        let side = 400;
        let backdrop = RgbaImage::from_fn(side, side, |x, y| {
            let dx = (x as f32 / side as f32 - 0.52) / 0.39;
            let dy = (y as f32 / side as f32 - 0.786) / 0.071;
            let a = 1. - (1. - dx * dx - dy * dy).max(0.).powi(2) * 0.24;
            Rgba([(222. * a) as u8, (230. * a) as u8, (243. * a) as u8, 255])
        });
        for i in 0..100 {
            let t = i as f32 / 100.;
            let u = ((t - 0.1) / 0.8).clamp(0., 1.);
            let angle = TAU * u * u * (3. - 2. * u);
            let r = Rig {
                age: 1.44 + 0.91 * (TAU * t).sin(),
                ..Default::default()
            };
            let mut frame = backdrop.clone();
            overlay(&mut frame, &self.pose(&r, angle, side)?, 0, 0);
            encoder.encode_frame(Frame::from_parts(
                frame,
                0,
                0,
                Delay::from_numer_denom_ms(40, 1),
            ))?;
        }
        Ok(())
    }

    fn sheet(&mut self, dir: &Path) -> Result<()> {
        let base = Rig {
            age: 0.6,
            ..Default::default()
        };
        let side = 320;
        let mut sheet = RgbaImage::from_pixel(4 * side, 3 * side, Rgba([224, 229, 242, 255]));
        for (i, (r, angle)) in [
            (base, 0.),
            (base, 0.48),
            (base, FRAC_PI_2 + 0.48),
            (base, PI + 0.48),
            (
                Rig {
                    walking: 1.,
                    side: 1.,
                    phase: 1.1,
                    ..base
                },
                0.,
            ),
            (
                Rig {
                    walking: 1.,
                    running: 1.,
                    phase: 2.7,
                    ..base
                },
                0.,
            ),
            (Rig { held: 1., ..base }, 0.),
            (Rig { nap: 1., ..base }, 0.),
            (
                Rig {
                    bat: 1.,
                    side: 1.,
                    ..base
                },
                0.,
            ),
            (Rig { roll: 2.65, ..base }, 0.),
            (
                Rig {
                    happy: 1.,
                    mew: 1.,
                    ..base
                },
                0.,
            ),
            (
                Rig {
                    stretch: 1.,
                    ..base
                },
                0.,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let image = self.pose(&r, angle, side)?;
            if i == 0 {
                println!(
                    "D3D11 software={} MSAA={} triangles={}",
                    self.gpu.is_software(),
                    self.gpu.samples(),
                    self.model.triangles()
                );
            }
            image.save(dir.join(format!("pose-{i}.png")))?;
            overlay(
                &mut sheet,
                &image,
                (i % 4) as i64 * side as i64,
                (i / 4) as i64 * side as i64,
            );
        }
        sheet.save(dir.join("sheet.png"))?;
        Ok(())
    }

    fn gestures(&mut self, dir: &Path) -> Result<()> {
        let base = Rig {
            age: 0.8,
            ..Default::default()
        };
        for (i, rig) in [
            Rig {
                head: [1., -0.6],
                eyes: [1., -0.75],
                ..base
            },
            Rig {
                happy: 1.,
                mew: 1.,
                ..base
            },
            Rig { happy: 1., ..base },
            Rig { held: 1., ..base },
            Rig {
                air: 1.,
                pitch: 0.74,
                ..base
            },
            Rig { roll: 2.5, ..base },
            Rig {
                bat: 1.,
                side: 1.,
                head: [0.6, 0.55],
                eyes: [1., 0.5],
                ..base
            },
            Rig { nap: 1., ..base },
        ]
        .iter()
        .enumerate()
        {
            let mut image = self.pose(rig, 0., 360)?;
            match i {
                2 => {
                    self.model.heart(0.5);
                    overlay(&mut image, &self.draw(55)?, 236, 14);
                }
                6 => {
                    self.model.yarn(0.42);
                    overlay(&mut image, &self.draw(68)?, 274, 237);
                }
                7 => {
                    self.model.dream();
                    overlay(&mut image, &self.draw(74)?, 204, 38);
                }
                _ => {}
            }
            image.save(dir.join(format!("gesture-{i}.png")))?;
        }
        Ok(())
    }
}

fn main() -> Result<()> {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    std::fs::create_dir_all(&dir)?;
    let gpu = if std::env::args_os().any(|arg| arg == "--warp") {
        Renderer::software()?
    } else {
        Renderer::new()?
    };
    let mut studio = Studio {
        gpu,
        model: Model::default(),
        buffer: SurfaceBuffer::default(),
    };
    studio.sheet(&dir)?;
    studio.icon(&dir)?;
    studio.gestures(&dir)?;
    if std::env::args_os().any(|arg| arg == "--turn") {
        studio.turn(&dir)?;
    }
    Ok(())
}
