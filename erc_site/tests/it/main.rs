//! What the site shows against what the checker says.

use erc_site::atlas::Atlas;
use erc_site::demo::Demo;
use erc_site::moved;
use erc_site::pages::Site;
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
        let sources = html.split("src=\"{{root}}book/assets/").skip(1);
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

/// The book and the site have one header in two templates, with the same links in the same order
#[test]
fn the_book_has_the_links_of_the_site() {
    let site = Site::read(&website().join("..")).unwrap();
    let pages = site.pages().unwrap();
    let nav = between(&pages[Path::new("index.html")], "<nav", "</nav>");
    let header = website().join("../docs-overrides/partials/header.html");
    let header = std::fs::read_to_string(header).unwrap();
    let book = between(&header, "{% macro links() %}", "{% endmacro %}")
        .replace(
            "{{ config.repo_url }}",
            "https://github.com/romixlab/better_erc",
        )
        .replace("{{ '../", "")
        .replace("' | url }}", "");
    assert_eq!(links(&nav), links(&book));
    assert_eq!(links(&nav).len(), 4);
}

fn between(text: &str, open: &str, close: &str) -> String {
    let (_, rest) = text.split_once(open).unwrap();
    rest.split_once(close).unwrap().0.to_owned()
}

/// The address and the words of each link
fn links(html: &str) -> Vec<(String, String)> {
    html.split("<a href=\"")
        .skip(1)
        .map(|a| {
            let (to, rest) = a.split_once('"').unwrap();
            let (_, rest) = rest.split_once('>').unwrap();
            let (words, _) = rest.split_once("</a>").unwrap();
            (to.to_owned(), words.to_owned())
        })
        .collect()
}

/// The addresses that the book had in the root of the site until 0.39.0. berc and other sites link to them, so none of
/// them may go.
#[test]
fn every_old_address_of_the_book_leads_to_its_page() {
    let old = include_str!("book-0.39.0.txt");
    let book = moved::addresses(&website().join("../docs")).unwrap();
    let missing: Vec<&str> = old
        .lines()
        .filter(|a| !book.iter().any(|b| b == a))
        .collect();
    assert!(missing.is_empty(), "no page in the book: {missing:?}");

    let out = tempfile::tempdir().unwrap();
    let page = |address: &str| out.path().join(address).join("index.html");
    for address in &book {
        let page = page(&format!("book/{address}"));
        std::fs::create_dir_all(page.parent().unwrap()).unwrap();
        std::fs::write(page, "<title>Its title</title>").unwrap();
    }
    let site = Site::read(&website().join("..")).unwrap().addresses();
    moved::write_redirects(&book, &site, out.path()).unwrap();
    for address in old.lines().filter(|a| !a.is_empty()) {
        let html = std::fs::read_to_string(page(address)).unwrap();
        let up = "../".repeat(address.matches('/').count());
        assert!(html.contains(&format!("<a href=\"{up}book/{address}\">")));
        assert!(html.contains("location.hash"), "{address} drops the anchor");
        assert!(html.contains("<title>Its title</title>"));
    }
    assert!(!page("").exists(), "the front page is not the book's");
}

/// The redirects are beside the book only where Zensical puts it
#[test]
fn the_book_is_built_where_the_site_expects_it() {
    let config = std::fs::read_to_string(website().join("../zensical.toml")).unwrap();
    let folder = moved::BOOK.trim_end_matches('/');
    assert!(config.contains(&format!("site_dir = \"site/{folder}\"")));
    assert!(config.contains(&format!("site_url = \"https://berc.vhrd.tech/{folder}/\"")));
}
