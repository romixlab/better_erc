//! Where the template of a project is: a path in the project file, or a file embedded in the root schematic.

use super::{EmbeddedSheet, SHEET_BYTES_MAX, built_in, parse};
use crate::libtable::expand;
use crate::sch::join;
use erc_model::Files;
use erc_model::drawing_sheet::{DrawingSheet, SheetTemplate, TemplateOrigin};
use std::collections::BTreeMap;

/// How a project names a file embedded in its root schematic
const EMBEDDED: &str = "kicad-embed://";
/// The project's directory in a path
const PROJECT_DIR: [&str; 2] = ["${KIPRJMOD}", "$(KIPRJMOD)"];

/// The values of KiCad's path variables, without the project's directory
pub(crate) type PathVars = BTreeMap<String, String>;

/// The template that `named` (the project's `page_layout_descr_file`) stands for, for the root sheet file `root`:
/// KiCad's own when it is empty, and with the reason when it cannot be read
pub(crate) fn find(
    files: &dyn Files,
    root: &str,
    named: &str,
    embedded: &[EmbeddedSheet],
    vars: &PathVars,
) -> SheetTemplate {
    let named = named.trim();
    if named.is_empty() {
        return SheetTemplate {
            sheet: built_in(),
            ..SheetTemplate::default()
        };
    }
    let (origin, read) = match named.strip_prefix(EMBEDDED) {
        Some(name) => (
            TemplateOrigin::Embedded(name.to_owned()),
            from_schematic(name, embedded),
        ),
        None => (
            TemplateOrigin::File(named.to_owned()),
            from_file(files, (root, named), vars),
        ),
    };
    match read {
        Ok(sheet) => SheetTemplate {
            origin,
            sheet,
            ..SheetTemplate::default()
        },
        Err(why) => SheetTemplate {
            origin,
            sheet: built_in(),
            problem: Some(format!(
                "The drawing sheet {named} is not drawn: {why}. KiCad's default sheet stands in for it."
            )),
            ..SheetTemplate::default()
        },
    }
}

fn from_schematic(name: &str, embedded: &[EmbeddedSheet]) -> Result<DrawingSheet, String> {
    let sheet = embedded.iter().find(|s| s.name == name);
    let sheet = sheet.ok_or("the root schematic has no embedded file of this name")?;
    parsed(sheet.decode()?)
}

fn from_file(
    files: &dyn Files,
    (root, named): (&str, &str),
    vars: &PathVars,
) -> Result<DrawingSheet, String> {
    let in_project = PROJECT_DIR.iter().find_map(|dir| named.strip_prefix(dir));
    let path = in_project.map_or(named, |rest| rest.trim_start_matches(['/', '\\']));
    let path = expand(path, &|name| vars.get(name).cloned())
        .ok_or("its path has a variable that KiCad's settings do not have")?;
    let file = files
        .read_at_most(&join(root, &path), SHEET_BYTES_MAX)
        .map_err(|e| e.to_string())?;
    parsed(file)
}

fn parsed(file: Vec<u8>) -> Result<DrawingSheet, String> {
    let text = String::from_utf8(file).map_err(|e| format!("it is not UTF-8: {e}"))?;
    parse::read(&text).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::MemFiles;

    const SHEET: &str = "(kicad_wks (version 20231118) (line (start 1 1) (end 2 2)))";

    #[test]
    fn a_path_is_taken_from_the_project_directory() {
        let vars = [("KICAD_USER_TEMPLATE_DIR".to_owned(), "/abs".to_owned())].into();
        let files = MemFiles::default()
            .with("p/lib/a.kicad_wks", SHEET)
            .with("/abs/a.kicad_wks", SHEET);
        for named in [
            "lib/a.kicad_wks",
            "${KIPRJMOD}/lib/a.kicad_wks",
            "../p/lib/a.kicad_wks",
            "/abs/a.kicad_wks",
            "${KICAD_USER_TEMPLATE_DIR}/a.kicad_wks",
        ] {
            let found = find(&files, "p/main.kicad_sch", named, &[], &vars);
            assert_eq!(found.problem, None, "{named}");
            assert_eq!(found.origin, TemplateOrigin::File(named.to_owned()));
            assert_eq!(found.sheet.items.len(), 1, "{named}");
        }
    }

    #[test]
    fn without_a_template_the_built_in_one_is_drawn() {
        let files = MemFiles::default().with("bad.kicad_wks", "(kicad_sch)");
        let none = find(&files, "main.kicad_sch", "", &[], &PathVars::new());
        assert_eq!((none.origin, none.problem), (TemplateOrigin::BuiltIn, None));
        for (named, why) in [
            ("gone.kicad_wks", "no such file"),
            ("bad.kicad_wks", "not a drawing sheet"),
            ("${HOME}/a.kicad_wks", "variable"),
            ("kicad-embed://a.kicad_wks", "no embedded file"),
        ] {
            let found = find(&files, "main.kicad_sch", named, &[], &PathVars::new());
            let problem = found.problem.unwrap();
            assert!(problem.contains(why), "{problem}");
            assert_eq!(found.sheet, built_in());
        }
    }
}
