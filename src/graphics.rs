//! One GPU context for the pet, transient toy and preferences portrait.
use crate::effects::Effects;
use depet::{
    config::{Appearance, Power},
    model::{Model, Renderer, SurfaceBuffer},
    rig::Rig,
};
use gpui::RenderImage;
#[cfg(target_os = "macos")]
use std::io::Result;
use std::{cell::RefCell, rc::Rc, sync::Arc};
#[cfg(windows)]
use windows::core::Result;

#[derive(Clone, Copy)]
pub enum Sprite<'a> {
    Kitten(&'a Rig, f32),
    Yarn(f32),
    Portrait(Appearance, f32),
}

pub struct Painted {
    pub image: Arc<RenderImage>,
    pub has_marks: bool,
    pub bounds: [usize; 4],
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

    fn paint(
        &mut self,
        sprite: Sprite<'_>,
        side: u32,
        marks: &mut Vec<u8>,
        power: Power,
    ) -> Result<Painted> {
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
            Sprite::Portrait(appearance, angle) => {
                model.thumbnail(appearance, angle);
                2
            }
        };
        let conserve = slot == 0 && self.renderer.is_software() && power != Power::Smooth;
        let mut bgra =
            self.renderer
                .draw_desktop(&mut self.surfaces[slot], model, side, conserve)?;
        let surface = &self.surfaces[slot];
        let bounds = surface.bounds();
        let has_marks = slot == 0
            && model
                .reaction(side)
                .and_then(|r| {
                    self.effects
                        .as_ref()?
                        .paint(r, side, &mut bgra, marks, bounds)
                })
                .is_some();
        // AppKit composites marks in place, including outside the mesh scissor.
        #[cfg(target_os = "macos")]
        if has_marks {
            Renderer::straighten(&mut bgra);
        } else {
            surface.straighten(&mut bgra);
        }
        #[cfg(windows)]
        surface.straighten(&mut bgra);
        let pixels = image::RgbaImage::from_raw(side, side, bgra)
            .expect("Renderer returns one packed frame");
        let image = Arc::new(RenderImage::new([image::Frame::new(pixels)]));
        Ok(Painted {
            image,
            has_marks,
            bounds,
        })
    }
}

#[derive(Clone)]
pub struct Graphics(Rc<RefCell<Pipeline>>);

impl Graphics {
    pub fn new(software: bool) -> Result<Self> {
        Ok(Self(Rc::new(RefCell::new(Pipeline::new(software)?))))
    }
    pub fn is_software(&self) -> bool {
        self.0.borrow().renderer.is_software()
    }
    pub fn paint(
        &self,
        sprite: Sprite<'_>,
        side: u32,
        marks: &mut Vec<u8>,
        power: Power,
    ) -> Result<Painted> {
        let mut pipeline = self.0.borrow_mut();
        match pipeline.paint(sprite, side, marks, power) {
            Ok(image) => Ok(image),
            Err(error) => {
                // All resources belong to the same device. Recreate the three
                // surfaces together after a driver reset and try WARP once.
                if !(1..=4096).contains(&side) {
                    return Err(error);
                }
                let mut replacement = Pipeline::new(pipeline.renderer.is_software())?;
                let image = match replacement.paint(sprite, side, marks, power) {
                    #[cfg(windows)]
                    Err(_) if !replacement.renderer.is_software() => {
                        replacement = Pipeline::new(true)?;
                        replacement.paint(sprite, side, marks, power)?
                    }
                    result => result?,
                };
                *pipeline = replacement;
                Ok(image)
            }
        }
    }
}
