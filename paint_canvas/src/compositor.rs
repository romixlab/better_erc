//! The GPU's part: draws each layer into a texture of its own and lays the textures into egui's picture.

use crate::meter::Meter;
use egui::{Context, Id, PaintCallbackInfo};
use egui_wgpu::{CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use paint_list::{Color, Layer, View};
use paint_vello::{Backend, Gpu, TARGET_FORMAT, Target};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandBuffer, CommandEncoder, Device, Queue, RenderPass,
    RenderPipeline, TextureView,
};

/// Bytes of the shader's `Place`
const PLACE: u64 = 16;

/// Makes the canvas able to draw in this app: call it once, with the render state eframe gives at the start.
/// Without it a canvas moves and answers, and shows nothing.
pub fn install(ctx: &Context, state: &RenderState) {
    let meter = Meter::default();
    meter.store(ctx);
    let compositor = Compositor {
        gpu: Mutex::new(Gpu::new(&state.device, &state.queue)),
        pipeline: Pipeline::new(&state.device, state.target_format),
        pictures: HashMap::new(),
        pass: 0,
        meter,
    };
    let mut renderer = state.renderer.write();
    renderer.callback_resources.insert(compositor);
}

/// Which picture: the canvas and the layer's name
type Key = (Id, &'static str);

struct Compositor {
    /// egui's resources are shared between threads and the renderer is not made for it. Only `prepare` uses it, which
    /// has it for itself and never waits for the lock.
    gpu: Mutex<Gpu>,
    pipeline: Pipeline,
    pictures: HashMap<Key, Picture>,
    /// The egui pass being drawn
    pass: u64,
    meter: Meter,
}

/// A layer's texture, and what it shows
struct Picture {
    layer: Arc<Layer>,
    view: View,
    background: Color,
    texture: TextureView,
    place: Buffer,
    bind_group: BindGroup,
    /// The last egui pass that showed it
    pass: u64,
}

/// A layer to show, one for each [`crate::Sight::paint`]
pub(crate) struct Showing {
    pub(crate) key: Key,
    pub(crate) layer: Arc<Layer>,
    pub(crate) view: View,
    pub(crate) background: Color,
    /// The canvas's top left pixel
    pub(crate) origin: [i32; 2],
    pub(crate) pass: u64,
}

impl Showing {
    fn is_in(&self, picture: &Picture) -> bool {
        Arc::ptr_eq(&self.layer, &picture.layer)
            && self.view == picture.view
            && self.background == picture.background
    }
}

impl CallbackTrait for Showing {
    fn prepare(
        &self,
        device: &Device,
        queue: &Queue,
        _screen: &ScreenDescriptor,
        _egui_encoder: &mut CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<CommandBuffer> {
        if let Some(compositor) = resources.get_mut::<Compositor>() {
            compositor.prepare(self, (device, queue));
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let compositor = resources.get::<Compositor>();
        if let Some((c, picture)) = compositor.and_then(|c| Some((c, c.pictures.get(&self.key)?))) {
            pass.set_pipeline(&c.pipeline.composite);
            pass.set_bind_group(0, &picture.bind_group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

impl Compositor {
    fn prepare(&mut self, showing: &Showing, (device, queue): (&Device, &Queue)) {
        if self.pass != showing.pass {
            // What the pass before did not show is gone from the screen
            let last = self.pass;
            self.pictures.retain(|_, p| p.pass == last);
            self.pass = showing.pass;
        }
        let known = self.pictures.get_mut(&showing.key);
        if let Some(picture) = known.filter(|p| showing.is_in(p)) {
            picture.pass = showing.pass;
            self.pipeline.place(queue, &picture.place, showing.origin);
            return;
        }
        let start = Instant::now();
        let size = |v: &View| (v.width, v.height);
        let old = self.pictures.remove(&showing.key);
        let mut picture = match old.filter(|p| size(&p.view) == size(&showing.view)) {
            Some(old) => Picture {
                layer: Arc::clone(&showing.layer),
                view: showing.view,
                background: showing.background,
                ..old
            },
            None => self.pipeline.picture(device, showing),
        };
        picture.pass = showing.pass;
        self.pipeline.place(queue, &picture.place, showing.origin);
        // An encoder of its own: the renderer uses its buffers again for the next layer
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("paint_canvas layer"),
        });
        let target = Target {
            encoder: &mut encoder,
            texture: &picture.texture,
        };
        let layers = [&*picture.layer];
        let gpu = self.gpu.get_mut().unwrap_or_else(PoisonError::into_inner);
        let drawn = gpu.draw(&picture.view, picture.background, &layers, target);
        match drawn {
            Ok(()) => {
                queue.submit([encoder.finish()]);
                self.meter.add(showing.key.1, start.elapsed());
                self.pictures.insert(showing.key, picture);
            }
            // It is tried again in the next frame that is drawn for another reason
            Err(e) => log::error!("layer {}: {e}", showing.key.1),
        }
    }
}

/// What lays a texture into egui's picture
struct Pipeline {
    composite: RenderPipeline,
    layout: BindGroupLayout,
    is_linear: bool,
}

impl Pipeline {
    fn new(device: &Device, format: wgpu::TextureFormat) -> Pipeline {
        let shader = device.create_shader_module(wgpu::include_wgsl!("composite.wgsl"));
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("paint_canvas"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let groups = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("paint_canvas"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let composite = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("paint_canvas"),
            layout: Some(&groups),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("pixel"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Pipeline {
            composite,
            layout,
            is_linear: format.is_srgb(),
        }
    }

    /// A picture with a texture as large as the view, nothing drawn in it yet
    fn picture(&self, device: &Device, showing: &Showing) -> Picture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(showing.key.1),
            size: wgpu::Extent3d {
                width: u32::from(showing.view.width),
                height: u32::from(showing.view.height),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TARGET_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let texture = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let place = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("paint_canvas place"),
            size: PLACE,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("paint_canvas"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: place.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&texture),
                },
            ],
        });
        Picture {
            layer: Arc::clone(&showing.layer),
            view: showing.view,
            background: showing.background,
            texture,
            place,
            bind_group,
            pass: showing.pass,
        }
    }

    fn place(&self, queue: &Queue, buffer: &Buffer, [x, y]: [i32; 2]) {
        let words = [x, y, i32::from(self.is_linear), 0];
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_ne_bytes()).collect();
        queue.write_buffer(buffer, 0, &bytes);
    }
}
