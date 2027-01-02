//! A copy of the site that opens from files. A browser shows a folder as a list of files, where a server gives its
//! `index.html`, so every link to a folder gets the file's name.

use crate::{Error, files_below, read, write};
use std::path::Path;

/// The site's address, which links may name in full
const HOME: &str = "https://berc.vhrd.tech/";

/// Copies the site and says where its front page is
///
/// # Errors
/// A file does not read or cannot be written.
pub fn copy(site: &Path, out: &Path) -> Result<String, Error> {
    for from in files_below(site)? {
        let path = from.strip_prefix(site).expect("it is below the folder");
        let to = out.join(path);
        if path.extension().is_some_and(|e| e == "html") {
            let depth = path.components().count() - 1;
            write(&to, &relink(&read(&from)?, &"../".repeat(depth)))?;
            continue;
        }
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| Error::io(dir, e))?;
        }
        std::fs::copy(&from, &to).map_err(|e| Error::io(&from, e))?;
    }
    Ok(out.join("index.html").display().to_string())
}

/// The page with `index.html` in each link to a folder of the site
fn relink(html: &str, root: &str) -> String {
    const LINK: &str = "href=";
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(i) = rest.find(LINK) {
        let (before, tail) = rest.split_at(i + LINK.len());
        out.push_str(before);
        // Zensical writes short attributes without quotes
        let quote = tail.chars().next().filter(|c| matches!(c, '"' | '\''));
        let value = &tail[quote.map_or(0, char::len_utf8)..];
        let end = match quote {
            Some(q) => value.find(q),
            None => value.find([' ', '>']),
        };
        let end = end.unwrap_or(value.len());
        let quoted = quote.map(String::from).unwrap_or_default();
        out.push_str(&quoted);
        out.push_str(&to_file(&value[..end], root));
        rest = &value[end..];
    }
    out + rest
}

fn to_file(link: &str, root: &str) -> String {
    let link = match link.strip_prefix(HOME) {
        Some(path) => format!("{root}{path}"),
        None if link.contains("://") || link.starts_with("mailto:") => return link.to_owned(),
        None => link.to_owned(),
    };
    let (path, hash) = link
        .split_once('#')
        .map_or((link.as_str(), None), |(p, h)| (p, Some(h)));
    let path = match path {
        "" if hash.is_some() => String::new(),
        "" | "." => "index.html".to_owned(),
        p if p.ends_with("..") => format!("{p}/index.html"),
        p if p.ends_with('/') => format!("{p}index.html"),
        p => p.to_owned(),
    };
    hash.map_or(path.clone(), |h| format!("{path}#{h}"))
}

#[cfg(test)]
mod tests {
    use super::relink;

    #[test]
    fn a_link_to_a_folder_names_its_file() {
        let of = |link: &str| relink(&format!("<a href=\"{link}\">"), "../");
        assert_eq!(of("atlas/"), "<a href=\"atlas/index.html\">");
        assert_eq!(
            of("../checks/#i2c"),
            "<a href=\"../checks/index.html#i2c\">"
        );
        assert_eq!(of("#top"), "<a href=\"#top\">");
        assert_eq!(of("web/a.css"), "<a href=\"web/a.css\">");
        assert_eq!(of("https://kicad.org/"), "<a href=\"https://kicad.org/\">");
        assert_eq!(
            of("https://berc.vhrd.tech/try/x/"),
            "<a href=\"../try/x/index.html\">"
        );
        assert_eq!(
            relink("<a href=../.. x>", ""),
            "<a href=../../index.html x>"
        );
    }
}
