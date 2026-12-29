//! Inspect all sides of the live 3D model without starting a desktop window.
use depet::{
    model::{Model, Renderer, SurfaceBuffer},
    rig::Rig,
};
use image::{Rgba, RgbaImage};
use std::{
    f32::consts::{FRAC_PI_2, PI},
    path::PathBuf,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(std::env::args_os().nth(1).expect("output directory"));
    std::fs::create_dir_all(&dir)?;
    let mut gpu = if std::env::args().any(|arg| arg == "--warp") {
        Renderer::software()?
    } else {
        Renderer::new()?
    };
    let mut buffer = SurfaceBuffer::default();
    let mut model = Model::default();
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
        model.kitten(&r, angle);
        let mut bytes = gpu.draw(&mut buffer, &model, side)?;
        if i == 0 {
            println!(
                "D3D11 software={} MSAA={} triangles={}",
                gpu.is_software(),
                gpu.samples(),
                model.triangles()
            );
        }
        for p in bytes.as_chunks_mut::<4>().0 {
            p.swap(0, 2);
        }
        let image = RgbaImage::from_raw(side, side, bytes).unwrap();
        image.save(dir.join(format!("pose-{i}.png")))?;
        image::imageops::overlay(
            &mut sheet,
            &image,
            (i % 4) as i64 * side as i64,
            (i / 4) as i64 * side as i64,
        );
    }
    sheet.save(dir.join("sheet.png"))?;
    Ok(())
}
