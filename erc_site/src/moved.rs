//! The book is below `/book/` and was at the root before. berc has printed links to the old addresses, so each of them
//! keeps a page that leads to the new one.

use crate::{Error, files_below, read, write};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The folder of the book in the site, `site_dir` of `zensical.toml`
pub const BOOK: &str = "book/";

/// The addresses of the book's pages, from the start of the book: each Markdown file of `docs` has a page
///
/// # Errors
/// The folder does not read.
pub fn addresses(docs: &Path) -> Result<Vec<String>, Error> {
    let mut all = Vec::new();
    for file in files_below(docs)? {
        let path = file.strip_prefix(docs).expect("it is below the folder");
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let path = if path.file_stem().is_some_and(|s| s == "index") {
            path.with_file_name("")
        } else {
            path.with_extension("")
        };
        let parts = path.components().map(|c| c.as_os_str().to_string_lossy());
        all.push(parts.map(|p| format!("{p}/")).collect());
    }
    Ok(all)
}

/// Writes a page at each old address of the book, except where the site has one of its own, and returns how many
///
/// # Errors
/// A page of the book is missing, or a file cannot be written.
pub fn write_redirects(book: &[String], site: &[String], out: &Path) -> Result<usize, Error> {
    let site: BTreeSet<&String> = site.iter().collect();
    let mut written = 0;
    for address in book {
        let page = PathBuf::from(format!("{BOOK}{address}index.html"));
        if !out.join(&page).is_file() {
            return Err(Error::demo(
                page.display(),
                "this page of the book is missing",
            ));
        }
        if !site.contains(address) {
            write(
                &out.join(address).join("index.html"),
                &redirect(address, &read(&out.join(&page))?),
            )?;
            written += 1;
        }
    }
    Ok(written)
}

/// The page at an old address. The script keeps the place on the page (`#...`); without scripts the reader lands at the
/// top of the new page.
pub fn redirect(address: &str, page: &str) -> String {
    let to = format!(
        "{}{BOOK}{address}",
        "../".repeat(address.matches('/').count())
    );
    let title = page
        .split_once("<title>")
        .and_then(|(_, rest)| rest.split_once("</title>"))
        .map_or("better_erc", |(title, _)| title);
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>{title}</title>\n\
         <link rel=\"canonical\" href=\"https://berc.vhrd.tech/{BOOK}{address}\">\n\
         <noscript><meta http-equiv=\"refresh\" content=\"0; url={to}\"></noscript></head>\n\
         <body><p>This page has moved to <a href=\"{to}\">berc.vhrd.tech/{BOOK}{address}</a>.</p>\n\
         <script>location.replace(document.links[0].href+location.search+location.hash)</script></body></html>\n"
    )
}
