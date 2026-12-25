//! The same layers on both backends: known pixels, and the GPU's picture against the CPU's.
//!
//! The GPU part runs on any adapter, a software one included, and is an error without one: a skipped test would read
//! as a passed one.

use paint_list::kurbo::{Affine, Circle, Line, Rect};
use paint_list::{Color, Fragment, Item, Layer, Level, Op, Picture, Stroke, View};
use paint_vello::{Backend, Cpu, Gpu, Pixels, TARGET_FORMAT, Target};
use std::sync::Arc;

const RED: Color = Color::from_rgb8(200, 0, 0);
const BLUE: Color = Color::from_rgb8(0, 0, 200);
const PAPER: Color = Color::from_rgb8(250, 250, 240);
const SIZE: u16 = 64;

/// A red square in a clip, a dashed blue line under it, a disc placed twice, once half as strong, and a picture of a
/// red and a clear half below
fn layer() -> Layer {
    let disc = Arc::new(Fragment::new(vec![Level {
        px_from: 0.0,
        items: vec![Item::fill(Circle::new((0.0, 0.0), 5.0), BLUE)],
    }]));
    let square = Item::fill(Rect::new(0.0, 0.0, 40.0, 40.0), RED);
    let faint = Op::Place {
        fragment: Arc::clone(&disc),
        transform: Affine::translate((50.0, 25.0)),
        opacity: 0.5,
    };
    let dashes = Stroke::new(2.0).dashed([2.0, 2.0]);
    Layer::new(vec![
        Item::new(Op::Clip {
            path: paint_list::kurbo::Shape::to_path(&Rect::new(4.0, 4.0, 24.0, 24.0), 0.1),
            items: vec![square],
        }),
        Item::stroke(Line::new((4.0, 40.0), (60.0, 40.0)), dashes, BLUE),
        Item::place(disc, Affine::translate((50.0, 10.0))),
        Item::new(faint),
        Item::image(picture(), Rect::new(8.0, 44.0, 40.0, 60.0)),
    ])
}

/// Eight by four pixels, the left half red
fn picture() -> Picture {
    let row = [[200, 0, 0, 255], [0, 0, 0, 0]].map(|half| half.repeat(4));
    Picture::new((8, 4), row.concat().repeat(4)).unwrap()
}

fn view() -> View {
    View::new((SIZE, SIZE), Affine::IDENTITY)
}

fn at(p: &Pixels, x: usize, y: usize) -> [u8; 4] {
    let i = (y * usize::from(p.width) + x) * 4;
    p.rgba[i..i + 4].try_into().unwrap()
}

fn is_near(a: &[u8], b: &[u8], by: u8) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= by)
}

fn on_cpu(layers: &[&Layer], background: Color) -> Pixels {
    Cpu::new().picture(&view(), background, layers).unwrap()
}

fn on_gpu(layers: &[&Layer], background: Color) -> Pixels {
    let instance = wgpu::Instance::default();
    let adapter = instance.request_adapter(&wgpu::RequestAdapterOptions::default());
    let adapter = pollster::block_on(adapter).expect("no GPU, not even a software one");
    let device = adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: adapter.limits(),
        ..wgpu::DeviceDescriptor::default()
    });
    let (device, queue) = pollster::block_on(device).unwrap();
    let extent = wgpu::Extent3d {
        width: u32::from(SIZE),
        height: u32::from(SIZE),
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let target = Target {
        encoder: &mut encoder,
        texture: &texture.create_view(&wgpu::TextureViewDescriptor::default()),
    };
    let mut gpu = Gpu::new(&device, &queue);
    gpu.draw(&view(), background, layers, target).unwrap();

    // A row of 64 pixels is the 256 bytes a copy wants its rows aligned to
    let row = u32::from(SIZE) * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row) * u64::from(SIZE),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let into = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        },
    };
    encoder.copy_texture_to_buffer(texture.as_image_copy(), into, extent);
    queue.submit([encoder.finish()]);
    buffer.map_async(wgpu::MapMode::Read, .., |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    Pixels {
        width: SIZE,
        height: SIZE,
        rgba: buffer.get_mapped_range(..).unwrap().to_vec(),
    }
}

#[test]
fn a_layer_is_drawn_with_its_clip_dashes_and_opacity() {
    let shown = on_cpu(&[&layer()], PAPER);
    let paper = [250, 250, 240, 255];
    assert_eq!(at(&shown, 10, 10), [200, 0, 0, 255], "in the clip");
    assert_eq!(at(&shown, 30, 30), paper, "outside of the clip");
    assert_eq!(at(&shown, 5, 40), [0, 0, 200, 255], "on a dash");
    assert_eq!(at(&shown, 9, 40), paper, "in a gap");
    assert_eq!(at(&shown, 50, 10), [0, 0, 200, 255], "the disc");
    assert_eq!(at(&shown, 10, 50), [200, 0, 0, 255], "the picture");
    assert_eq!(at(&shown, 36, 50), paper, "its clear half");
    assert_eq!(at(&shown, 10, 62), paper, "below it");
    let faint = at(&shown, 50, 25);
    assert!(is_near(&faint, &[125, 125, 220, 255], 2), "{faint:?}");
}

#[test]
fn a_layer_without_a_ground_leaves_the_rest_clear() {
    let shown = on_cpu(&[&layer()], Color::TRANSPARENT);
    assert_eq!(at(&shown, 30, 30), [0; 4]);
}

#[test]
fn the_gpu_draws_what_the_cpu_draws() {
    let layer = layer();
    let (cpu, gpu) = (on_cpu(&[&layer], PAPER), on_gpu(&[&layer], PAPER));
    let pixels = cpu.rgba.chunks(4).zip(gpu.rgba.chunks(4));
    let far = pixels.filter(|(a, b)| !is_near(a, b, 6)).count();
    assert_eq!(far, 0, "pixels that differ by more than 6 of 255");
}
