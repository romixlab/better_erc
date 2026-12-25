//! The list's drawing calls as Vello's: both renderers have the same ones, on types of their own.

macro_rules! vello_sink {
    ($vello:ident, $scene:ty, $pictures:ty) => {
        /// A scene with the caches its glyphs and pictures need
        struct Drawing<'a> {
            scene: &'a mut $scene,
            resources: &'a mut $vello::Resources,
            pictures: $pictures,
        }

        impl paint_list::Sink for Drawing<'_> {
            fn fill(
                &mut self,
                transform: paint_list::kurbo::Affine,
                path: &paint_list::kurbo::BezPath,
                rule: paint_list::Fill,
                colour: paint_list::Color,
            ) {
                self.scene.set_transform(transform);
                self.scene.set_fill_rule(rule);
                self.scene.set_paint(colour);
                self.scene.fill_path(path);
            }

            fn stroke(
                &mut self,
                transform: paint_list::kurbo::Affine,
                path: &paint_list::kurbo::BezPath,
                stroke: &paint_list::kurbo::Stroke,
                colour: paint_list::Color,
            ) {
                self.scene.set_transform(transform);
                self.scene.set_stroke(stroke.clone());
                self.scene.set_paint(colour);
                self.scene.stroke_path(path);
            }

            fn glyphs(
                &mut self,
                transform: paint_list::kurbo::Affine,
                run: &paint_list::GlyphRun<'_>,
                colour: paint_list::Color,
            ) {
                self.scene.set_transform(transform);
                self.scene.set_fill_rule(paint_list::Fill::NonZero);
                self.scene.set_paint(colour);
                let size = run.font_size;
                let glyphs = run.glyphs.iter().map(|g| glifo::Glyph {
                    id: g.id,
                    x: g.x * size,
                    y: g.y * size,
                });
                let mut builder = self
                    .scene
                    .glyph_run(self.resources, run.font)
                    .font_size(size)
                    .normalized_coords(run.coords)
                    .hint(run.is_hinted);
                if let Some(degrees) = run.slant {
                    // y points down, so a slant to the right is a negative skew
                    let skew = -f64::from(degrees).to_radians().tan();
                    builder = builder.glyph_transform(paint_list::kurbo::Affine::skew(skew, 0.0));
                }
                // An error names glyphs the font has no outline for: the others are drawn, and there is nothing
                // better to show for these
                let _skipped = builder.fill_glyphs(glyphs);
            }

            fn image(
                &mut self,
                transform: paint_list::kurbo::Affine,
                picture: &paint_list::PictureLevel,
                opacity: f32,
            ) {
                // A renderer that cannot take it leaves it out
                let Some(image) = self.pictures.source(picture) else {
                    return;
                };
                let sampler = $vello::peniko::ImageSampler::new().with_alpha(opacity);
                self.scene.set_transform(transform);
                self.scene.set_paint($vello::Image { image, sampler });
                let (width, height) = (picture.width(), picture.height());
                let size = (f64::from(width), f64::from(height));
                self.scene
                    .fill_rect(&paint_list::kurbo::Rect::from_origin_size((0.0, 0.0), size));
            }

            fn push_clip(
                &mut self,
                transform: paint_list::kurbo::Affine,
                path: &paint_list::kurbo::BezPath,
            ) {
                self.scene.set_transform(transform);
                self.scene.set_fill_rule(paint_list::Fill::NonZero);
                self.scene.push_clip_path(path);
            }

            fn pop_clip(&mut self) {
                self.scene.pop_clip();
            }
        }
    };
}

pub(crate) use vello_sink;
