//! Pictures without a GPU.

use crate::sink::vello_sink;
use crate::{Backend, DrawError};
use paint_list::{Color, Layer, View};
use vello_cpu::peniko::ImageAlphaType;
use vello_cpu::{
    Level, Pixmap, RasterizerSettings, RenderContext, RenderMode, RenderSettings, Resources,
    TargetInit,
};

vello_sink!(vello_cpu, RenderContext);

/// A picture in memory: rows from the top, four bytes a pixel (red, green, blue, alpha), not premultiplied
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pixels {
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<u8>,
}

/// Draws with vello_cpu.
///
/// The pictures are the same on every PC of a kind: it uses the instructions each of them has, and the exact pipeline.
#[derive(Debug, Default)]
pub struct Cpu {
    resources: Resources,
}

impl Cpu {
    pub fn new() -> Cpu {
        Cpu::default()
    }

    /// The picture of the layers in a view
    pub fn picture(
        &mut self,
        view: &View,
        background: Color,
        layers: &[&Layer],
    ) -> Result<Pixels, DrawError> {
        let mut pixels = Pixels::default();
        self.draw(view, background, layers, &mut pixels)?;
        Ok(pixels)
    }
}

impl Backend for Cpu {
    type Target<'a> = &'a mut Pixels;

    fn draw(
        &mut self,
        view: &View,
        background: Color,
        layers: &[&Layer],
        target: &mut Pixels,
    ) -> Result<(), DrawError> {
        let settings = RenderSettings {
            level: Level::baseline(),
            num_threads: 0,
        };
        let mut scene = RenderContext::new_with(view.width, view.height, settings);
        let mut drawing = Drawing {
            scene: &mut scene,
            resources: &mut self.resources,
        };
        for layer in layers {
            layer.encode(view, &mut drawing);
        }
        scene.flush();
        let mut pixmap = Pixmap::new(view.width, view.height);
        let settings = RasterizerSettings {
            render_mode: RenderMode::OptimizeQuality,
            target_init: TargetInit::Clear(background),
            ..RasterizerSettings::default()
        };
        scene.render_with(&mut pixmap, &mut self.resources, settings);
        *target = Pixels {
            width: view.width,
            height: view.height,
            rgba: pixmap.take_rgba8(ImageAlphaType::Alpha),
        };
        Ok(())
    }
}
