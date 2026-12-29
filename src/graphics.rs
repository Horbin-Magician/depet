//! One GPU context for the pet, transient toy and preferences portrait.
use depet::{
    model::{Model, Renderer, SurfaceBuffer},
    rig::Rig,
};
use gpui::RenderImage;
use std::{cell::RefCell, rc::Rc, sync::Arc};
use windows::core::Result;

#[derive(Clone, Copy)]
pub enum Sprite<'a> {
    Kitten(&'a Rig, f32),
    Yarn(f32),
    Heart(f32),
    Dream,
    Portrait(f32),
}

struct Pipeline {
    renderer: Renderer,
    surfaces: [SurfaceBuffer; 3],
    model: Model,
}

impl Pipeline {
    fn new(software: bool) -> Result<Self> {
        Ok(Self {
            renderer: if software {
                Renderer::software()?
            } else {
                Renderer::new()?
            },
            surfaces: Default::default(),
            model: Model::default(),
        })
    }

    fn paint(&mut self, sprite: Sprite<'_>, side: u32) -> Result<Arc<RenderImage>> {
        let model = &mut self.model;
        let slot = match sprite {
            Sprite::Kitten(r, angle) => {
                model.kitten(r, angle);
                0
            }
            Sprite::Yarn(spin) => {
                model.yarn(spin);
                1
            }
            Sprite::Heart(age) => {
                model.heart(age);
                1
            }
            Sprite::Dream => {
                model.dream();
                1
            }
            Sprite::Portrait(angle) => {
                model.kitten(
                    &Rig {
                        age: 0.6,
                        ..Default::default()
                    },
                    angle,
                );
                2
            }
        };
        let bgra = self.renderer.draw(&mut self.surfaces[slot], model, side)?;
        let pixels =
            image::RgbaImage::from_raw(side, side, bgra).expect("D3D11 returns one packed frame");
        Ok(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
    }
}

#[derive(Clone)]
pub struct Graphics(Rc<RefCell<Pipeline>>);

impl Graphics {
    pub fn new(software: bool) -> Result<Self> {
        Ok(Self(Rc::new(RefCell::new(Pipeline::new(software)?))))
    }
    pub fn paint(&self, sprite: Sprite<'_>, side: u32) -> Result<Arc<RenderImage>> {
        let mut pipeline = self.0.borrow_mut();
        match pipeline.paint(sprite, side) {
            Ok(image) => Ok(image),
            Err(error) => {
                // All resources belong to the same device. Recreate the three
                // surfaces together after a driver reset and try WARP once.
                if !(1..=4096).contains(&side) {
                    return Err(error);
                }
                let mut replacement = Pipeline::new(pipeline.renderer.is_software())?;
                let image = replacement.paint(sprite, side).or_else(|_| {
                    replacement = Pipeline::new(true)?;
                    replacement.paint(sprite, side)
                })?;
                *pipeline = replacement;
                Ok(image)
            }
        }
    }
}
