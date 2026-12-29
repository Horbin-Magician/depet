//! One GPU context for the pet, transient toy and preferences portrait.
use crate::effects::Effects;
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
    Portrait(f32),
}

pub struct Painted {
    pub image: Arc<RenderImage>,
    pub below: Option<Vec<u8>>,
}

struct Pipeline {
    effects: Option<Effects>,
    renderer: Renderer,
    surfaces: [SurfaceBuffer; 3],
    model: Model,
}

impl Pipeline {
    fn new(software: bool) -> Result<Self> {
        Ok(Self {
            effects: Effects::new(),
            renderer: if software {
                Renderer::software()?
            } else {
                Renderer::new()?
            },
            surfaces: Default::default(),
            model: Model::default(),
        })
    }

    fn paint(&mut self, sprite: Sprite<'_>, side: u32) -> Result<Painted> {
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
            Sprite::Portrait(angle) => {
                model.thumbnail(angle);
                2
            }
        };
        let mut bgra = self
            .renderer
            .draw_premultiplied(&mut self.surfaces[slot], model, side)?;
        let below = if slot == 0 {
            model
                .reaction(side)
                .and_then(|r| self.effects.as_ref()?.paint(r, side, &mut bgra))
        } else {
            None
        };
        Renderer::straighten(&mut bgra);
        let pixels =
            image::RgbaImage::from_raw(side, side, bgra).expect("D3D11 returns one packed frame");
        let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
        Ok(Painted { image, below })
    }
}

#[derive(Clone)]
pub struct Graphics(Rc<RefCell<Pipeline>>);

impl Graphics {
    pub fn new(software: bool) -> Result<Self> {
        Ok(Self(Rc::new(RefCell::new(Pipeline::new(software)?))))
    }
    pub fn paint(&self, sprite: Sprite<'_>, side: u32) -> Result<Painted> {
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
