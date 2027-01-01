//! Fixtures shared by the tests

#![allow(dead_code)]

pub mod smart_pdf;

use erc_model::MemFiles;
use std::io::{Cursor, Write};
use std::path::Path;

/// A golden name, the importer the registry must pick, the main file and the files beside it
pub const CASES: &[(&str, &str, &str, &[&str])] = &[
    (
        "altium",
        "altium",
        "netlist_altium_edif.edf",
        &["netlist_altium_wirelist.net"],
    ),
    (
        "altium_from_wirelist",
        "altium",
        "netlist_altium_wirelist.net",
        &["netlist_altium_edif.edf"],
    ),
    ("altium_edif_only", "altium", "netlist_altium_edif.edf", &[]),
    (
        "altium_wirelist_only",
        "altium",
        "netlist_altium_wirelist.net",
        &[],
    ),
    (
        "orcad",
        "orcad",
        "netlist_orcad_pstxnet.dat",
        &["netlist_orcad_pstxprt.dat", "netlist_orcad_pstchip.dat"],
    ),
    (
        "orcad_from_pstchip",
        "orcad",
        "netlist_orcad_pstchip.dat",
        &["netlist_orcad_pstxprt.dat", "netlist_orcad_pstxnet.dat"],
    ),
    (
        "orcad_pstxnet_only",
        "orcad",
        "netlist_orcad_pstxnet.dat",
        &[],
    ),
    ("pnp_kicad", "pnp", "pnp_kicad.csv", &[]),
    ("pnp_altium_no_units", "pnp", "pnp_altium_no_units.csv", &[]),
    (
        "pnp_altium_with_units",
        "pnp",
        "pnp_altium_with_units.csv",
        &[],
    ),
    ("pnp_allegro", "pnp", "pnp_allegro.csv", &[]),
    ("pdf_smart", "pdf", "smart_pdf.pdf", &[]),
];

pub fn fixture(name: &str) -> Vec<u8> {
    let p = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name);
    std::fs::read(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display()))
}

pub fn files(main: &str, others: &[&str]) -> MemFiles {
    let mut f = MemFiles::default().with(main, fixture(main));
    for o in others {
        f = f.with(*o, fixture(o));
    }
    f
}

/// The document element of an IPC-2581 file, with what stands before it
const IPC2581: &[u8] = br#"<?xml version="1.0" encoding="UTF-8"?>
<IPC-2581 revision="C" xmlns="http://webstds.ipc.org/2581"><Content/></IPC-2581>
"#;

pub fn zipped(members: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, contents) in members {
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file(*name, options).unwrap();
        zip.write_all(contents).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Files that are recognised as boards of any tool, by name
pub fn board_files() -> Vec<(&'static str, Vec<u8>)> {
    let matrix: &[u8] = b"STEP {\n  COL=1\n  NAME=PCB\n}\n";
    let mut tar = tar::Builder::new(Vec::new());
    let mut header = tar::Header::new_ustar();
    header.set_size(matrix.len() as u64);
    tar.append_data(&mut header, "job/matrix/matrix", matrix)
        .unwrap();
    let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    gz.write_all(&tar.into_inner().unwrap()).unwrap();
    vec![
        ("board.xml", IPC2581.to_vec()),
        ("board_xml.zip", zipped(&[("board.xml", IPC2581)])),
        ("job.zip", zipped(&[("matrix/matrix", matrix)])),
        ("job.tgz", gz.finish().unwrap()),
    ]
}
