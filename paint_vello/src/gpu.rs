//! The screen's backend.

use crate::pictures::Pictures;
use crate::sink::vello_sink;
use crate::{Backend, DrawError};
use paint_list::{Color, Layer, PictureLevel, View};
use vello_gpu::{
    ClearSettings, ImageSource, RenderOptions, RenderSize, RenderTarget, RenderTargetConfig,
    Renderer, Resources, Scene, TargetInit, TextureBindings, TextureId, TextureRegion,
};
use wgpu::{
    CommandEncoder, Device, Extent3d, Queue, TexelCopyBufferLayout, TextureDescriptor,
    TextureDimension, TextureFormat, TextureUsages, TextureView, TextureViewDescriptor,
};

vello_sink!(vello_gpu, Scene, Uploads<'a>);

/// Puts pictures into textures
struct Uploads<'a> {
    device: &'a Device,
    queue: &'a Queue,
    textures: &'a mut Pictures<TextureView>,
}

impl Uploads<'_> {
    /// `None` for a picture larger than a texture of this GPU
    fn source(&mut self, picture: &PictureLevel) -> Option<ImageSource> {
        let side = u32::from(picture.width().max(picture.height()));
        if side > self.device.limits().max_texture_dimension_2d {
            return None;
        }
        let (device, queue) = (self.device, self.queue);
        self.textures
            .get(picture, || upload(device, queue, picture));
        let id = TextureId(picture.rgba().id());
        Some(ImageSource::external_texture(id, TextureRegion::Full, true))
    }
}

fn upload(device: &Device, queue: &Queue, picture: &PictureLevel) -> TextureView {
    let (width, height) = (u32::from(picture.width()), u32::from(picture.height()));
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&TextureDescriptor {
        label: Some("paint_vello picture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(width * 4),
        rows_per_image: None,
    };
    let into = texture.as_image_copy();
    queue.write_texture(into, picture.rgba().data(), layout, size);
    texture.create_view(&TextureViewDescriptor::default())
}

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
    device: Device,
    queue: Queue,
    renderer: Renderer,
    resources: Resources,
    scene: Scene,
    size: (u16, u16),
    depth: TextureView,
    pictures: Pictures<TextureView>,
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
            device: device.clone(),
            queue: queue.clone(),
            renderer,
            resources,
            size,
            pictures: Pictures::default(),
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
        self.pictures.tidy();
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
            pictures: Uploads {
                device: &self.device,
                queue: &self.queue,
                textures: &mut self.pictures,
            },
        };
        for layer in layers {
            layer.encode(view, &mut drawing);
        }
        let mut bindings = TextureBindings::new();
        for (id, texture) in self.pictures.iter() {
            bindings.insert(TextureId(id), texture.clone());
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
                &bindings,
                options,
            )
            .map_err(|e| DrawError(e.to_string()))
    }
}
