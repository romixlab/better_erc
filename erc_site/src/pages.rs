//! The pages of the site, filled from `website/` and written beside the pages of the book.
//!
//! A page is HTML with slots in double braces:
//!
//! | Slot | What it gives |
//! |---|---|
//! | `{{include NAME}}` | `website/partials/NAME.html`, filled too |
//! | `{{root}}` | the way from the page to the root of the site (`../../`, empty on the front page) |
//! | `{{version}}`, `{{checks}}`, `{{done}}`, `{{progress}}`, `{{planned}}` | the version and the counts of the catalogue |
//! | `{{title}}`, `{{summary}}`, `{{name}}`, `{{settings}}`, `{{content}}` | of the demo whose page it is |
//! | `{{nav}}` | the links of the header, with a mark on the page itself |
//! | `{{ids}}` | the checks of the demo, each a link to its page in the book |
//! | `{{cards}}` | a card for each demo with a page |
//! | `{{book ID}}` | the address of a check's page in the book |
//! | `{{said CHECK CONTROL=OPTION ...: TEXT}}` | TEXT, which the finding of CHECK must say in that setting |
//! | `{{only CHECKS CONTROL=OPTION ...: TEXT}}` | TEXT, for a setting where just these checks report (`-` for none) |
//!
//! A slot that does not hold stops the build, so a page cannot quote what the checker does not say.

use crate::atlas::{Atlas, Status};
use crate::demo::Demo;
use crate::record::{Recording, Said};
use crate::{Error, VERSION, files_below, read, write};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::time::Instant;

/// The folder of the styles, scripts, fonts and pictures in the site
const ASSETS: &str = "web";

/// The page of a demo is this partial around the demo's `page.html`
const DEMO_PARTIAL: &str = "try";

/// Partials in partials: deeper is a loop
const INCLUDE_DEPTH_MAX: usize = 4;

/// What the pages are filled from
pub struct Site {
    website: PathBuf,
    pub atlas: Atlas,
    pub recordings: Vec<Recording>,
}

/// The page a text is filled for
struct Page<'s> {
    /// From the root of the site, `try/i2c-pull-up/` or empty
    address: &'s str,
    demo: Option<&'s Recording>,
    content: &'s str,
}

/// Writes the site into `out`, where the book is built already, and says what it did
///
/// # Errors
/// A source does not read, the checker disagrees with a demo, a page of the book would be overwritten, or a page of
/// the book is missing.
pub fn build(repo: &Path, out: &Path) -> Result<String, Error> {
    let start = Instant::now();
    let site = Site::read(repo)?;
    // Before the recording, which takes longest
    for address in site.addresses() {
        free(out, &Path::new(&address).join("index.html"))?;
    }
    let wrong = site.disagreements()?;
    if !wrong.is_empty() {
        return Err(Error::demo("website/demos", wrong.join("\n")));
    }
    let mut pages = site.pages()?;
    pages.extend(site.scripts()?);
    let recorded = start.elapsed();
    for path in pages.keys() {
        free(out, path)?;
    }
    for (path, text) in &pages {
        write(&out.join(path), text)?;
    }
    copy_assets(&repo.join("website/assets"), &out.join(ASSETS))?;
    sitemap(out, &site.addresses())?;
    missing_pages(&repo.join("docs"), out)?;
    let settings: usize = site.recordings.iter().map(Recording::len).sum();
    Ok(format!(
        "{} files of the site written, {} demos with {settings} settings recorded in {:.1} s",
        pages.len(),
        site.recordings.len(),
        recorded.as_secs_f32()
    ))
}

fn copy_assets(assets: &Path, to: &Path) -> Result<(), Error> {
    for from in files_below(assets)? {
        let to = to.join(from.strip_prefix(assets).expect("it is below the folder"));
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        std::fs::copy(&from, &to).map_err(|e| Error::io(&from, e))?;
    }
    Ok(())
}

/// Refuses an address that the book has
fn free(out: &Path, path: &Path) -> Result<(), Error> {
    if out.join(path).exists() {
        return Err(Error::demo(
            path.display(),
            "the book has a page at this address",
        ));
    }
    Ok(())
}

/// The book's pages keep their addresses: each Markdown file of `docs` has its page
fn missing_pages(docs: &Path, out: &Path) -> Result<(), Error> {
    for file in files_below(docs)? {
        let path = file.strip_prefix(docs).expect("it is below the folder");
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let page = match path.file_stem() {
            Some(stem) if stem == "index" => path.with_file_name("index.html"),
            _ => path.with_extension("").join("index.html"),
        };
        if !out.join(&page).is_file() {
            return Err(Error::demo(
                page.display(),
                "this page of the book is missing",
            ));
        }
    }
    Ok(())
}

/// The links of the header; the book has the same in `docs-overrides/partials/header.html`
fn nav(address: &str, root: &str) -> String {
    let links = [
        ("atlas/", "Atlas"),
        ("try/", "Try a check"),
        ("book/", "Book"),
    ];
    let mut out = String::new();
    for (to, name) in links {
        let here = if address.starts_with(to) {
            " aria-current=\"page\""
        } else {
            ""
        };
        write!(out, "<a href=\"{root}{to}\"{here}>{name}</a>").expect("a String takes all");
    }
    out + "<a href=\"https://github.com/romixlab/better_erc\">Source</a>"
}

/// Adds the pages to the sitemap of the book, when it has one
fn sitemap(out: &Path, addresses: &[String]) -> Result<(), Error> {
    const END: &str = "</urlset>";
    let path = out.join("sitemap.xml");
    if !path.is_file() {
        return Ok(());
    }
    let text = read(&path)?;
    let mut urls = String::new();
    for a in addresses {
        let loc = format!("<loc>https://berc.vhrd.tech/{a}</loc>");
        if !text.contains(&loc) {
            writeln!(urls, "<url>{loc}</url>").expect("a String takes all");
        }
    }
    write(&path, &text.replace(END, &format!("{urls}{END}")))
}

impl Site {
    /// Reads the catalogue and the demos
    ///
    /// # Errors
    /// A source does not read.
    pub fn read(repo: &Path) -> Result<Site, Error> {
        let website = repo.join("website");
        let path = website.join("specimens.toml");
        let hints = toml::from_str(&read(&path)?).map_err(|e| Error::demo(path.display(), e))?;
        let atlas = Atlas::read(&repo.join("docs"), &hints)?;
        let demos = Demo::all(&website)?;
        let recordings = demos
            .into_iter()
            .map(Demo::open)
            .collect::<Result<_, _>>()?;
        Ok(Site {
            website,
            atlas,
            recordings,
        })
    }

    /// Where the checker disagrees with a demo
    ///
    /// # Errors
    /// A `demo.toml` names an option that it does not have.
    pub fn disagreements(&self) -> Result<Vec<String>, Error> {
        let mut all = Vec::new();
        for r in &self.recordings {
            all.extend(r.disagreements()?);
        }
        Ok(all)
    }

    /// The demos with a page of their own, in the order of the checks in the catalogue
    fn with_page(&self) -> Vec<&Recording> {
        let mut all: Vec<&Recording> = self
            .recordings
            .iter()
            .filter(|r| r.demo.address.is_none())
            .collect();
        let place = |r: &Recording| {
            let id = &r.demo.checks[0];
            let mut entries = self.atlas.catalogue.entries.iter();
            entries.position(|e| e.id == *id)
        };
        all.sort_by_key(|r| place(r));
        all
    }

    /// The addresses of the pages
    pub fn addresses(&self) -> Vec<String> {
        let own = ["", "atlas/", "try/"].map(str::to_owned);
        let demos = self.with_page().into_iter().map(|r| r.demo.address());
        own.into_iter().chain(demos).collect()
    }

    /// The HTML pages, by their paths in the site
    ///
    /// # Errors
    /// A page is missing, or one of its slots does not hold.
    pub fn pages(&self) -> Result<BTreeMap<PathBuf, String>, Error> {
        let mut out = BTreeMap::new();
        for (name, address) in [("index", ""), ("atlas", "atlas/"), ("try", "try/")] {
            let text = read(&self.website.join("pages").join(format!("{name}.html")))?;
            let front = self.recordings.iter().find(|r| {
                // The front page is the page of the demo at the root
                r.demo.address.as_deref() == Some(address)
            });
            let page = Page {
                address,
                demo: front,
                content: "",
            };
            out.insert(
                PathBuf::from(address).join("index.html"),
                self.fill(&text, &page, 0)?,
            );
        }
        for r in self.with_page() {
            let address = r.demo.address();
            let content = read(&r.demo.dir.join("page.html"))?;
            let page = Page {
                address: &address,
                demo: Some(r),
                content: &content,
            };
            let text = self.fill(&format!("{{{{include {DEMO_PARTIAL}}}}}"), &page, 0)?;
            out.insert(Path::new(&address).join("index.html"), text);
        }
        Ok(out)
    }

    /// The scripts that are written from the catalogue and the recordings, by their paths in the site. Every setting of
    /// every demo runs for them.
    ///
    /// # Errors
    /// A demo has no `figure.js`, or the checker cannot run on a setting.
    pub fn scripts(&self) -> Result<BTreeMap<PathBuf, String>, Error> {
        let mut out = BTreeMap::new();
        for r in &self.recordings {
            let scripts = Path::new(ASSETS).join("demos").join(&r.demo.name);
            out.insert(scripts.join("demo.js"), r.script()?);
            let figure = read(&r.demo.dir.join("figure.js"))?;
            out.insert(scripts.join("figure.js"), figure);
        }
        let with_page: Vec<&Demo> = self.with_page().iter().map(|r| &r.demo).collect();
        out.insert(
            Path::new(ASSETS).join("catalogue.js"),
            self.atlas.script(&with_page),
        );
        Ok(out)
    }

    fn fill(&self, text: &str, page: &Page, depth: usize) -> Result<String, Error> {
        let mut out = String::with_capacity(text.len());
        let mut rest = text;
        while let Some(open) = rest.find("{{") {
            out.push_str(&rest[..open]);
            let slot = &rest[open + 2..];
            let close = slot
                .find("}}")
                .ok_or_else(|| self.wrong(page, "{{ without }}"))?;
            out.push_str(&self.slot(slot[..close].trim(), page, depth)?);
            rest = &slot[close + 2..];
        }
        out.push_str(rest);
        Ok(out)
    }

    fn wrong(&self, page: &Page, why: impl std::fmt::Display) -> Error {
        Error::demo(format!("the page /{}", page.address), why)
    }

    fn slot(&self, slot: &str, page: &Page, depth: usize) -> Result<String, Error> {
        let (name, rest) = slot.split_once(' ').unwrap_or((slot, ""));
        Ok(match name {
            "root" => "../".repeat(page.address.matches('/').count()),
            "version" => VERSION.to_owned(),
            "checks" => self.atlas.plates.len().to_string(),
            "done" => self.atlas.count(Status::Done).to_string(),
            "progress" => self.atlas.count(Status::InProgress).to_string(),
            "planned" => self.atlas.count(Status::Planned).to_string(),
            "cards" => self.cards(page)?,
            "nav" => nav(page.address, &self.slot("root", page, depth)?),
            "book" => self.book(rest, page)?,
            "include" if depth < INCLUDE_DEPTH_MAX => {
                let path = self.website.join("partials").join(format!("{rest}.html"));
                self.fill(read(&path)?.trim_end(), page, depth + 1)?
            }
            _ => self.slot_of_demo(name, rest, page, depth)?,
        })
    }

    /// The way from the page to the page of a check in the book
    fn book(&self, id: &str, page: &Page) -> Result<String, Error> {
        let entry = self.atlas.catalogue.entry(id);
        let e = entry.ok_or_else(|| self.wrong(page, format!("no check {id}")))?;
        let root = self.slot("root", page, 0)?;
        Ok(format!("{root}checks/{}/{}/", e.page, e.anchor))
    }

    /// The slots that only a page with a demo has
    fn slot_of_demo(
        &self,
        name: &str,
        rest: &str,
        page: &Page,
        depth: usize,
    ) -> Result<String, Error> {
        let demo = || {
            page.demo
                .ok_or_else(|| self.wrong(page, format!("{{{{{name}}}}} on a page without a demo")))
        };
        Ok(match name {
            "title" => escape(&demo()?.demo.title),
            "summary" => escape(&demo()?.demo.summary),
            "name" => demo()?.demo.name.clone(),
            "ids" => {
                let link = |id: &String| {
                    let to = self.book(id, page)?;
                    Ok(format!("<a href=\"{to}\">{id}</a>"))
                };
                let links: Result<Vec<_>, Error> = demo()?.demo.checks.iter().map(link).collect();
                links?.join(", ")
            }
            "settings" => demo()?.demo.settings().len().to_string(),
            "content" => self.fill(page.content, page, depth + 1)?,
            "said" | "only" => self.held(name, rest, page, demo()?)?,
            _ => return Err(self.wrong(page, format!("no slot {{{{{name}}}}}"))),
        })
    }

    /// The text of a `said` or `only` slot, once the recording bears it out
    fn held(&self, kind: &str, rest: &str, page: &Page, r: &Recording) -> Result<String, Error> {
        let wrong = |why: &str| self.wrong(page, format!("{{{{{kind} {rest}}}}}: {why}"));
        let (setting, text) = rest
            .split_once(": ")
            .ok_or_else(|| wrong("no `: ` before the text"))?;
        let mut words = setting.split_whitespace();
        let checks = words.next().ok_or_else(|| wrong("no check"))?;
        let at = words
            .map(|w| {
                let (c, o) = w
                    .split_once('=')
                    .ok_or_else(|| wrong("not CONTROL=OPTION"))?;
                Ok((c.to_owned(), o.to_owned()))
            })
            .collect::<Result<BTreeMap<_, _>, Error>>()?;
        let said = r.at(&at)?;
        if kind == "said" {
            let says = |s: &&Said| s.message.contains(text) || s.fix.contains(text);
            if !said.iter().filter(|s| s.check == checks).any(|s| says(&s)) {
                return Err(wrong("no finding says so"));
            }
        } else {
            let want: BTreeSet<&str> = checks.split(',').filter(|c| *c != "-").collect();
            let own = said.iter().map(|s| s.check.as_str());
            let got: BTreeSet<&str> = own
                .filter(|c| r.demo.checks.iter().any(|d| d == c))
                .collect();
            if got != want {
                return Err(wrong(&format!("better_erc reports {got:?}")));
            }
        }
        Ok(escape(text))
    }

    fn cards(&self, page: &Page) -> Result<String, Error> {
        let root = self.slot("root", page, 0)?;
        let mut out = String::new();
        for r in self.with_page() {
            let d = &r.demo;
            writeln!(
                out,
                "<li><a href=\"{root}{}\"><b>{}</b><span>{}</span><small>{}</small></a></li>",
                d.address(),
                escape(&d.title),
                escape(&d.summary),
                d.checks.join(", ")
            )
            .expect("a String takes all");
        }
        Ok(out)
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}
