//! The picture of a footprint review in the book, light and dark: a made-up part, its footprint over the land pattern
//! of its datasheet, which the test draws. `just book-pictures` draws it again.

use super::testpdf::{TestPage, write};
use super::tests::{parts_file, symbol_text};
use super::*;
use egui::Theme;
use egui_kittest::{Harness, SnapshotOptions, SnapshotResults, try_image_snapshot_options};

/// Page points to the millimetre of the land pattern
const SCALE: f32 = 50.0;
/// The middle of the land pattern on the page
const MIDDLE: [f32; 2] = [180.0, 190.0];
/// The middle of each pad, and the size of all, millimetres
const PADS: [[f32; 2]; 5] = [
    [-1.1, -0.95],
    [-1.1, 0.0],
    [-1.1, 0.95],
    [1.1, 0.95],
    [1.1, -0.95],
];
const PAD: [f32; 2] = [1.0, 0.6];
/// The upper share of the page that the picture shows: the app's hints about the keys lie over the rest
const SHOWN: f32 = 0.88;
/// The pad of the footprint that is too short
const SHORT: usize = 3;

fn on_page(at: [f32; 2]) -> [f32; 2] {
    [MIDDLE[0] + at[0] * SCALE, MIDDLE[1] + at[1] * SCALE]
}

/// The outline of each pad with the dimensions between them
fn land_pattern() -> TestPage {
    let mut page = TestPage::default();
    let [w, h] = PAD.map(|mm| mm * SCALE / 2.0);
    for pad in PADS {
        let [x, y] = on_page(pad);
        let corners = [
            [x - w, y - h],
            [x + w, y - h],
            [x + w, y + h],
            [x - w, y + h],
        ];
        for (i, a) in corners.iter().enumerate() {
            let b = corners[(i + 1) % corners.len()];
            page.wide.push(([a[0], a[1], b[0], b[1]], 1.0));
        }
    }
    let [left, top] = on_page(PADS[0]);
    let [right, _] = on_page(PADS[4]);
    let [_, second] = on_page(PADS[1]);
    let (above, beside) = (top - 45.0, left - 55.0);
    page.lines = vec![
        [left, above, right, above],
        [left, above - 5.0, left, top - h - 3.0],
        [right, above - 5.0, right, top - h - 3.0],
        [beside, top, beside, second],
        [beside - 5.0, top, left - w - 3.0, top],
        [beside - 5.0, second, left - w - 3.0, second],
    ];
    let text = |x: f32, y: f32, size: f32, t: &str| (x, y, size, t.to_owned());
    page.texts = vec![
        text(20.0, 35.0, 13.0, "Recommended land pattern (mm)"),
        text(MIDDLE[0] - 9.0, above - 4.0, 10.0, "2.20"),
        text(beside - 24.0, (top + second) / 2.0 + 3.0, 10.0, "0.95"),
        text(20.0, 300.0, 10.0, "Pads 1.00 x 0.60, all five equal"),
    ];
    page
}

fn footprint_text() -> String {
    let mut out = String::from(
        "(footprint \"Demo_5\"\n\t(version 20240108)\n\t(generator \"pcbnew\")\n\t(layer \"F.Cu\")\n\t(attr smd)\n",
    );
    for (i, [x, y]) in PADS.into_iter().enumerate() {
        let [w, h] = PAD;
        // Shorter at the outer end
        let (x, w) = if i == SHORT {
            (x - 0.15, w - 0.3)
        } else {
            (x, w)
        };
        out += &format!(
            "\t(pad \"{}\" smd rect (at {x} {y}) (size {w} {h}) (layers \"F.Cu\" \"F.Paste\" \"F.Mask\"))\n",
            i + 1
        );
    }
    out + ")\n"
}

/// A symbol library with one symbol, its footprint and its datasheet
fn library(dir: &Path) -> PathBuf {
    let pretty = dir.join("Demo.pretty");
    std::fs::create_dir(&pretty).unwrap();
    std::fs::write(pretty.join("Demo_5.kicad_mod"), footprint_text()).unwrap();
    let table = format!(
        "(fp_lib_table (version 7)\n  (lib (name \"Demo\")(type \"KiCad\")(uri \"{}\")(options \"\")(descr \"\")))\n",
        pretty.display()
    );
    std::fs::write(dir.join("fp-lib-table"), table).unwrap();
    let pdf = dir.join("DEMO-5.pdf");
    std::fs::write(&pdf, write([360.0, 360.0], &[land_pattern()])).unwrap();
    let symbol = symbol_text(
        "Part",
        &[
            ("Footprint", "Demo:Demo_5"),
            ("Datasheet", &pdf.display().to_string()),
            ("MPN", "DEMO-5"),
        ],
    );
    let file = dir.join("Demo.kicad_sym");
    let text = format!(
        "(kicad_symbol_lib (version 20231120) (generator \"kicad_symbol_editor\")\n{symbol})\n"
    );
    std::fs::write(&file, text).unwrap();
    file
}

#[test]
fn a_pad_shorter_than_the_land_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let symbols = library(dir.path());
    let settings = FootprintReviewSettings {
        font_dirs: Vec::new(),
        library_search: Vec::new(),
        library_name: Vec::new(),
        parts_source: Some(parts_file(dir.path(), &["DEMO-5"])),
        ..Default::default()
    };
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 760.0))
        .with_pixels_per_point(2.0)
        .with_context_setup(super::tests::app_look)
        .wgpu()
        .build_ui_state(
            |ui, state: &mut FootprintReview| state.ui(ui, Id::unique("fp book")),
            FootprintReview::with(settings, Arc::new(|_: &str| {})),
        );
    h.run();
    let ctx = h.ctx.clone();
    h.state_mut().open_path(&ctx, &symbols);
    h.run();
    egui_kittest::kittest::Queryable::get_by_label(&h, "Demo:Part").click();
    h.run();
    h.run();
    h.state_mut().rt.pdf.as_mut().unwrap().wait_idle(&ctx);
    h.run();
    let state = h.state_mut();
    state.scale = Some(Scale {
        mm_per_point: 1.0 / f64::from(SCALE),
        page: 0,
        mm: 2.2,
        note: None,
    });
    state.place.origin = MIDDLE;
    let canvas = state.rt.canvas;
    state.zoom = canvas.height() / 360.0;
    state.pan = [(canvas.width() - 360.0 * state.zoom) / 2.0, 0.0];
    h.run();
    h.state_mut().rt.pdf.as_mut().unwrap().wait_idle(&ctx);
    h.run();
    let pictures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/assets/app");
    let options = SnapshotOptions::new().output_path(pictures);
    let mut results = SnapshotResults::new();
    for (theme, suffix) in [(Theme::Light, "light"), (Theme::Dark, "dark")] {
        h.ctx.set_theme(theme);
        h.state_mut().invert = Some(theme == Theme::Dark);
        h.remove_cursor();
        h.run();
        let mut picture = h.render().unwrap();
        let page = h.state().zoom * 360.0;
        let left = canvas.center().x - page / 2.0;
        let [x, y, width, height] =
            [left, canvas.top(), page, page * SHOWN].map(|v| (v * 2.0).round() as u32);
        let picture = image::imageops::crop(&mut picture, x, y, width, height).to_image();
        results.add(try_image_snapshot_options(
            &picture,
            format!("footprint-review-{suffix}"),
            &options,
        ));
    }
}
