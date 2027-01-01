//! A KiCad board file whose schematic is not there: the layout, and the parts, pins and nets the board names

use crate::board_parts::board;
use crate::file_name;
use crate::notes::Notes;
use erc_kicad::{netclass, pcb, pro};
use erc_model::{
    Confidence, Design, Files, ImportError, ImportOptions, Imported, Importer, Provenance, Source,
};

/// A `.kicad_pcb`, or the `.kicad_pro` beside it, without a `.kicad_sch` of that name. A board with its schematic is
/// [`erc_kicad::KicadImporter`]'s.
pub struct KicadBoardImporter;

const PROJECT: &str = ".kicad_pro";
const SCHEMATIC: &str = ".kicad_sch";
const BOARD: &str = ".kicad_pcb";

/// The name of the design without the extension, when `main` is a board or a project file
fn stem(main: &str) -> Option<&str> {
    main.strip_suffix(BOARD)
        .or_else(|| main.strip_suffix(PROJECT))
}

/// A file as UTF-8 text, `None` when it is not there
fn text(files: &dyn Files, path: &str) -> Result<Option<String>, ImportError> {
    let Some(bytes) = files.read(path) else {
        return Ok(None);
    };
    String::from_utf8(bytes)
        .map(Some)
        .map_err(|e| ImportError::Invalid {
            file: path.to_owned(),
            message: format!("not UTF-8: {e}"),
        })
}

impl Importer for KicadBoardImporter {
    fn name(&self) -> &'static str {
        "kicad-board"
    }

    fn sniff(&self, src: &Source) -> Confidence {
        let Some(stem) = stem(&src.main) else {
            return Confidence::No;
        };
        let head = |path: &str| src.files.head(path, 64);
        let is_board = head(&format!("{stem}{BOARD}"))
            .is_some_and(|b| b.trim_ascii_start().starts_with(b"(kicad_pcb"));
        if is_board && head(&src.main).is_some() && head(&format!("{stem}{SCHEMATIC}")).is_none() {
            Confidence::Yes
        } else {
            Confidence::No
        }
    }

    fn is_board_only(&self) -> bool {
        true
    }

    fn import(&self, src: &Source, opts: &ImportOptions) -> Result<Imported, ImportError> {
        let stem = stem(&src.main).ok_or_else(|| ImportError::Unsupported(src.main.clone()))?;
        let file = format!("{stem}{BOARD}");
        let board_text =
            text(src.files, &file)?.ok_or_else(|| ImportError::Missing(file.clone()))?;
        let (layout, mut notes) = pcb::read(&board_text, &file)?;
        let source = Provenance::Board { file: file.clone() };
        let mut own = Notes::default();
        let mut out = board(file_name(stem), self.name(), layout, &source, &mut own);
        notes.extend(own.into_vec());
        let project_file = format!("{stem}{PROJECT}");
        if let Some(project_text) = text(src.files, &project_file)? {
            let (project, said) = pro::read(&project_text, &project_file)?;
            notes.extend(said);
            project.apply(&mut out);
            out.source.files.insert(0, project_file.clone());
            netclass::resolve(&mut out, &Provenance::KicadProject { file: project_file });
        }
        if opts.no_layout {
            out.layout = None;
        }
        out.finish();
        Ok(Imported {
            design: Design::single(out),
            notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::{EcadPinType, MemFiles, NetKind};

    /// U1 with the pin names KiCad 10 writes, a connector with names of its own, a DNP resistor, a logo and a test point
    /// that the board alone has
    const TEXT: &str = r#"(kicad_pcb (version 20260206) (generator "pcbnew") (generator_version "10.0")
 (layers (0 "F.Cu" signal) (2 "B.Cu" signal))
 (footprint "Lib:SOT-23" (layer "F.Cu") (at 10 10)
  (property "Reference" "U1") (property "Value" "REG") (property "Mpn1" "ABC-1")
  (attr smd)
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "GND") (pinfunction "GND_1") (pintype "power_in"))
  (pad "2" smd rect (at 2 0) (size 1 1) (layers "F.Cu") (net "Net-(U1-OUT)") (pinfunction "OUT_2") (pintype "output"))
  (pad "3" smd rect (at 4 0) (size 1 1) (layers "F.Cu") (net "unconnected-(U1-NC-Pad3)") (pinfunction "NC_3") (pintype "no_connect+no_connect")))
 (footprint "Lib:Conn" (layer "F.Cu") (at 20 10)
  (property "Reference" "J1") (property "Value" "IO")
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "GND") (pinfunction "Pin_1") (pintype "passive"))
  (pad "2" smd rect (at 2 0) (size 1 1) (layers "F.Cu") (net "Net-(U1-OUT)") (pinfunction "Pin_2") (pintype "passive")))
 (footprint "Lib:R" (layer "F.Cu") (at 30 10)
  (property "Reference" "R1") (property "Value" "10k")
  (attr smd exclude_from_bom dnp)
  (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu") (net "GND") (pinfunction "1") (pintype "passive")))
 (footprint "Lib:Logo" (layer "F.Cu") (at 40 10)
  (property "Reference" "REF**") (property "Value" "Logo") (attr board_only)))
"#;

    fn files() -> MemFiles {
        MemFiles::default().with("b.kicad_pcb", TEXT)
    }

    fn read(main: &str, files: &MemFiles) -> erc_model::Board {
        let src = Source::new(main, files);
        assert_eq!(KicadBoardImporter.sniff(&src), Confidence::Yes);
        let read = KicadBoardImporter
            .import(&src, &ImportOptions::default())
            .unwrap();
        read.design.boards.into_iter().next().unwrap()
    }

    #[test]
    fn a_board_gives_its_parts_pins_and_nets() {
        let b = read("b.kicad_pcb", &files());
        let names: Vec<&str> = b.parts.iter().map(|p| p.designator.as_str()).collect();
        assert_eq!(names, ["J1", "R1", "U1"], "the logo is no part");
        let pins = |designator: &str| -> Vec<(&str, &str, Option<EcadPinType>)> {
            b.pins
                .iter()
                .filter(|p| b.part(p.part).designator == designator)
                .map(|p| (p.number.as_str(), p.name.as_str(), p.etype.get().copied()))
                .collect()
        };
        assert_eq!(
            pins("U1"),
            [
                ("1", "GND", Some(EcadPinType::PowerIn)),
                ("2", "OUT", Some(EcadPinType::Output)),
                ("3", "NC", Some(EcadPinType::NoConnect)),
            ]
        );
        let passive = Some(EcadPinType::Passive);
        assert_eq!(
            pins("J1"),
            [("1", "Pin_1", passive), ("2", "Pin_2", passive)],
            "names of the symbol"
        );
        assert_eq!(pins("R1"), [("1", "", passive)]);
        let nets: Vec<(&str, NetKind, usize)> = b
            .nets
            .iter()
            .map(|n| (n.name.as_str(), n.kind, n.pins.len()))
            .collect();
        assert_eq!(
            nets,
            [
                ("GND", NetKind::Named, 3),
                ("Net-(U1-OUT)", NetKind::Auto, 2),
                ("unconnected-(U1-NC-Pad3)", NetKind::Unconnected, 1),
            ]
        );
        let part = |d: &str| b.parts.iter().find(|p| p.designator == d).unwrap();
        assert_eq!(part("U1").field("Mpn1"), Some("ABC-1"));
        assert_eq!(part("R1").flags.dnp.get(), Some(&true));
        assert_eq!(part("R1").flags.in_bom.get(), Some(&false));
        assert!(part("U1").flags.dnp.is_empty(), "the file says nothing");
        let layout = b.layout.as_ref().unwrap();
        assert!(layout.pads.iter().all(|p| p.net.is_some()));
        assert_eq!(
            layout
                .footprints
                .iter()
                .filter(|f| f.part.is_some())
                .count(),
            3
        );
    }

    #[test]
    fn the_project_file_gives_the_net_classes() {
        let project = r#"{"net_settings": {"classes": [{"name": "Default"}, {"name": "Power"}],
            "netclass_patterns": [{"netclass": "Power", "pattern": "GND"}]}}"#;
        let files = files().with("b.kicad_pro", project);
        for main in ["b.kicad_pcb", "b.kicad_pro"] {
            let b = read(main, &files);
            let gnd = b.nets.iter().find(|n| n.name == "GND").unwrap();
            let class = gnd.class.get().map_or("", String::as_str);
            assert!(class.starts_with("Power"), "{main}: {class}");
            // The file that was opened comes first
            let mut files = b.source.files.clone();
            assert_eq!(files[0], main);
            files.sort();
            assert_eq!(files, ["b.kicad_pcb", "b.kicad_pro"]);
        }
    }

    #[test]
    fn a_board_with_its_schematic_is_the_project_of_another_importer() {
        let both = files().with("b.kicad_sch", "(kicad_sch)");
        let of = |main: &str, files: &MemFiles| KicadBoardImporter.sniff(&Source::new(main, files));
        assert_eq!(of("b.kicad_pcb", &both), Confidence::No);
        let no_board = MemFiles::default().with("b.kicad_pro", "{}");
        assert_eq!(of("b.kicad_pro", &no_board), Confidence::No);
        assert_eq!(of("missing.kicad_pcb", &no_board), Confidence::No);
    }
}
