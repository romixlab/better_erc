//! The screen's backend.

use crate::sink::vello_sink;
use crate::{Backend, DrawError};
use paint_list::{Color, Layer, View};
use vello_gpu::{
    ClearSettings, RenderOptions, RenderSize, RenderTarget, RenderTargetConfig, Renderer,
    Resources, Scene, TargetInit, TextureBindings,
};
use wgpu::{CommandEncoder, Device, Queue, TextureFormat, TextureView};

vello_sink!(vello_gpu, Scene);

/// The format of the textures it draws into: sRGB values as they are, premultiplied
pub const TARGET_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// Where a picture goes
#[derive(Debug)]
pub struct Target<'a> {
    /// Gets the commands. It has to be submitted before the next picture is drawn: the renderer writes what a picture
    /// needs to buffers that the next one uses again.
    pub encoder: &'a mut CommandEncoder,
    /// Of a texture in [`TARGET_FORMAT`], as large as the view
    pub texture: &'a TextureView,
}

/// Draws with vello_gpu
pub struct Gpu {
    renderer: Renderer,
    resources: Resources,
    scene: Scene,
    size: (u16, u16),
    depth: TextureView,
}

impl Gpu {
    /// Makes the pipelines on a device
    pub fn new(device: &Device, queue: &Queue) -> Gpu {
        let size = (1, 1);
        let config = RenderTargetConfig {
            format: TARGET_FORMAT,
            width: size.0,
            height: size.1,
        };
        let (renderer, resources) = Renderer::new(device, queue, &config);
        Gpu {
            depth: depth(&renderer, size),
            scene: Scene::new(size.0, size.1),
            renderer,
            resources,
            size,
        }
    }
}

fn depth(renderer: &Renderer, (width, height): (u16, u16)) -> TextureView {
    renderer.create_depth_texture_view(&RenderSize { width, height })
}

impl Backend for Gpu {
    type Target<'a> = Target<'a>;

    fn draw(
        &mut self,
        view: &View,
        background: Color,
        layers: &[&Layer],
        target: Target<'_>,
    ) -> Result<(), DrawError> {
        let size = (view.width, view.height);
        if self.size == size {
            self.scene.reset();
        } else {
            self.scene = Scene::new(size.0, size.1);
            self.depth = depth(&self.renderer, size);
            self.size = size;
        }
        let mut drawing = Drawing {
            scene: &mut self.scene,
            resources: &mut self.resources,
        };
        for layer in layers {
            layer.encode(view, &mut drawing);
        }
        let mut options = RenderOptions::default();
        options.target_init = TargetInit::Clear(ClearSettings::Viewport { color: background });
        let into = RenderTarget {
            view: target.texture,
            depth_view: Some(&self.depth),
        };
        self.renderer
            .render(
                &self.scene,
                &mut self.resources,
                target.encoder,
                into,
                &TextureBindings::new(),
                options,
            )
            .map_err(|e| DrawError(e.to_string()))
    }
}
