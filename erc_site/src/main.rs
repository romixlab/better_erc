//! Writes the website of better_erc.

use erc_site::demo::Demo;
use erc_site::{Error, pages, preview};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
Writes the website of better_erc (website/) beside the pages of the book.

Usage:
  erc_site build SITE            write the site into SITE, the folder that Zensical built the book into
  erc_site preview SITE OUT      copy a built site to OUT so that it opens from files, without a server
  erc_site sheet DEMO [C=O]... OUT   write the sheet and the project file of a setting of a demo into OUT,
                                 to open them in KiCad or run `berc check` on them

Examples:
  erc_site build site
  erc_site sheet i2c-pull-up r=47k s=400k /tmp/pull-up

Run it in the root of the repository.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let done = match args[..] {
        ["build", site] => pages::build(Path::new("."), Path::new(site)),
        ["preview", site, out] => preview::copy(Path::new(site), Path::new(out)),
        ["sheet", demo, ref at @ .., out] => sheet(demo, at, Path::new(out)),
        ["--help" | "-h"] => {
            println!("{USAGE}");
            return ExitCode::SUCCESS;
        }
        ["--version" | "-V"] => {
            println!("erc_site {}", erc_site::VERSION);
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match done {
        Ok(said) => {
            println!("{said}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("erc_site: {e}");
            ExitCode::FAILURE
        }
    }
}

fn sheet(name: &str, at: &[&str], out: &Path) -> Result<String, Error> {
    let demo = Demo::load(&PathBuf::from("website/demos").join(name))?;
    let mut setting = BTreeMap::new();
    for a in at {
        let (control, option) = a.split_once('=').ok_or_else(|| Error::Source {
            at: (*a).to_owned(),
            why: "not CONTROL=OPTION".to_owned(),
        })?;
        setting.insert(control.to_owned(), option.to_owned());
    }
    let (sheet, project) = demo.files(&demo.setting(&setting)?)?;
    let io = |e| Error::Io(out.to_owned(), e);
    std::fs::create_dir_all(out).map_err(io)?;
    let file = out.join(demo.sheet_file());
    std::fs::write(&file, sheet).map_err(io)?;
    std::fs::write(out.join(format!("{name}.berc.toml")), project).map_err(io)?;
    Ok(file.display().to_string())
}
