//! What the site shows against what the checker says.

use erc_site::atlas::Atlas;
use erc_site::demo::Demo;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn website() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../website")
}

/// Each `demo.toml` states which checks report with each option; the checker has the last word
#[test]
fn demos_agree_with_the_checker() {
    let mut wrong = Vec::new();
    for demo in Demo::all(&website()).unwrap() {
        wrong.extend(demo.open().unwrap().disagreements().unwrap());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The text of the pages is filled from the recordings, so a finding that a page names and no run gives fails here
#[test]
fn pages_fill() {
    let repo = website().join("..");
    let site = erc_site::pages::Site::read(&repo).unwrap();
    let pages = site.pages().unwrap();
    for (path, html) in &pages {
        assert!(!html.contains("{{"), "{} has a slot left", path.display());
    }
}

/// An option that names what the demo does not have is an error, not the good option
#[test]
fn an_unknown_option_is_refused() {
    let demo = Demo::load(&website().join("demos/pump-controller")).unwrap();
    let at = |c: &str, o: &str| BTreeMap::from([(c.to_owned(), o.to_owned())]);
    assert!(demo.setting(&at("pu", "470")).is_ok());
    assert!(demo.setting(&at("pu", "471")).is_err());
    assert!(demo.setting(&at("pull", "470")).is_err());
}

/// The panel of the atlas may cut the finding, never the fix
#[test]
fn the_atlas_has_every_fix_whole() {
    let repo = website().join("..");
    let atlas = Atlas::read(&repo.join("docs"), &BTreeMap::new()).unwrap();
    let fixes = atlas.plates.iter().flat_map(|p| {
        let of_finding = p.finding.as_ref().map(|(_, fix)| fix);
        [Some(&p.fix), of_finding].map(|fix| (&p.entry.id, fix))
    });
    for (id, fix) in fixes {
        let fix = fix.map_or("", String::as_str);
        assert!(!fix.ends_with('…'), "the fix of {id} is cut: {fix}");
    }
}

/// The pictures of the app are those of the book, so that they are drawn again with it
#[test]
fn the_pictures_from_the_book_are_there() {
    let pictures = ["index", "atlas"].map(|page| {
        let page = website().join("pages").join(format!("{page}.html"));
        let html = std::fs::read_to_string(page).unwrap();
        let sources = html.split("src=\"{{root}}assets/").skip(1);
        sources
            .map(|s| s.split('"').next().unwrap().to_owned())
            .collect::<Vec<_>>()
    });
    assert!(pictures.iter().all(|p| !p.is_empty()));
    for picture in pictures.iter().flatten() {
        let file = website().join("../docs/assets").join(picture);
        assert!(file.is_file(), "the book has no picture {picture}");
    }
}
