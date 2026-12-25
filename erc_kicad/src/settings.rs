//! KiCad's own preferences: the font eeschema draws a text in that names none, and its colour theme.

use crate::libtable::{KicadVars, VERSIONS, config_dirs, kicad_config_dir};
use crate::theme::{built_in, kicad_default};
use erc_model::geometry::Theme;
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The largest `eeschema.json` or theme file read
const JSON_BYTES_MAX: u64 = 4 << 20;

/// eeschema's default font (`appearance.default_font` of `eeschema.json`) of the newest KiCad whose configuration
/// has one (`$KICAD_CONFIG_HOME/<version>` or the platform's, as [`crate::libtable::kicad_config_dir`]); `None`
/// without one. `KiCad Font` is KiCad's stroke font.
pub fn default_font() -> Option<String> {
    dirs().iter().find_map(|d| default_font_in(d))
}

/// The default font of the `eeschema.json` in `dir`, when it is there and says one
pub fn default_font_in(dir: &Path) -> Option<String> {
    appearance(dir, "default_font")
}

/// The colour theme chosen in the schematic editor of the newest KiCad whose configuration there is, with KiCad's
/// default colours for the keys it leaves out; KiCad's default without a configuration
pub fn theme() -> ChosenTheme {
    theme_among(&dirs())
}

/// The theme chosen in the first of `dirs` that has one; KiCad's default without any
pub fn theme_among(dirs: &[PathBuf]) -> ChosenTheme {
    dirs.iter().find_map(|d| theme_in(d)).unwrap_or_default()
}

/// The folder where KiCad keeps the templates of the user, in a path of a project
const USER_TEMPLATES: &str = "KICAD_USER_TEMPLATE_DIR";

/// The values of KiCad's path variables: those of its settings (*Configure Paths*), of the environment, and the
/// folders KiCad takes by itself. Without `KIPRJMOD`, which each project has its own of.
pub fn path_vars() -> BTreeMap<String, String> {
    let config = kicad_config_dir();
    let mut vars = KicadVars::new(Path::new("."), config.as_deref()).known();
    vars.remove("KIPRJMOD");
    let templates = user_template_dirs(&|k| std::env::var_os(k));
    if let Some(dir) = templates.into_iter().find(|d| d.is_dir()) {
        let dir = || dir.to_string_lossy().into_owned();
        vars.entry(USER_TEMPLATES.to_owned()).or_insert_with(dir);
    }
    vars
}

/// Where KiCad keeps the user's templates when nothing says otherwise, the newest version first, with `env` the
/// process environment: `kicad/<version>/template` in `$KICAD_DOCUMENTS_HOME`, else in the user's data directory
/// on Linux and in `Documents` elsewhere
fn user_template_dirs(env: &dyn Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let from = |key: &str| env(key).filter(|d| !d.is_empty()).map(PathBuf::from);
    let bases: Vec<PathBuf> = match from("KICAD_DOCUMENTS_HOME") {
        Some(dir) => vec![dir.join("kicad")],
        None => {
            let home = from("HOME");
            let bases = [
                from("XDG_DATA_HOME").map(|d| d.join("kicad")),
                home.as_ref().map(|h| h.join(".local/share/kicad")),
                home.as_ref().map(|h| h.join("Documents/KiCad")),
                from("USERPROFILE").map(|h| h.join("Documents/KiCad")),
            ];
            bases.into_iter().flatten().collect()
        }
    };
    let versions = VERSIONS.iter().map(|v| format!("{v}.0/template"));
    versions
        .flat_map(|sub| bases.iter().map(move |b| b.join(&sub)))
        .collect()
}

/// A colour theme with what went wrong on the way to it
#[derive(Clone, Debug, PartialEq)]
pub struct ChosenTheme {
    pub theme: Theme,
    /// Why the chosen one was not read; `theme` is then KiCad's default
    pub problem: Option<String>,
}

impl Default for ChosenTheme {
    /// KiCad's default theme
    fn default() -> ChosenTheme {
        ChosenTheme {
            theme: kicad_default(),
            problem: None,
        }
    }
}

/// The theme that the `eeschema.json` in `dir` names (`appearance.color_theme`): a built-in one, or
/// `colors/NAME.json` beside it. `None` without such a file or name.
pub fn theme_in(dir: &Path) -> Option<ChosenTheme> {
    let name = appearance(dir, "color_theme")?;
    if let Some(theme) = built_in(&name) {
        return Some(ChosenTheme {
            theme,
            problem: None,
        });
    }
    let read = theme_file(dir, &name);
    Some(match read {
        Ok(theme) => ChosenTheme {
            theme: theme.over(&kicad_default()),
            problem: None,
        },
        Err(why) => ChosenTheme {
            theme: kicad_default(),
            problem: Some(format!(
                "KiCad's colour theme {name} is not used: {why}. The colours are those of KiCad's default theme."
            )),
        },
    })
}

fn theme_file(dir: &Path, name: &str) -> Result<Theme, String> {
    // KiCad names a theme by its file in `colors`: anything else would leave that folder
    if name.contains(['/', '\\']) || name.starts_with('.') {
        return Err("its name is no file name".to_owned());
    }
    let path = dir.join("colors").join(format!("{name}.json"));
    let text = bounded(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    crate::theme::read(&text)
}

/// The directories KiCad keeps its configuration in, whether they are there or not, the newest version first
pub fn dirs() -> Vec<PathBuf> {
    config_dirs(&|k| std::env::var_os(k))
}

/// A text of the `appearance` in the `eeschema.json` of `dir`; `None` for an empty one
fn appearance(dir: &Path, key: &str) -> Option<String> {
    let text = bounded(&dir.join("eeschema.json")).ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let value = json["appearance"][key].as_str()?.trim();
    (!value.is_empty()).then(|| value.to_owned())
}

/// The text of a file, its first [`JSON_BYTES_MAX`] bytes: what is longer is no JSON any more
fn bounded(path: &Path) -> std::io::Result<String> {
    let mut text = String::new();
    let file = std::fs::File::open(path)?;
    file.take(JSON_BYTES_MAX).read_to_string(&mut text)?;
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use erc_model::geometry::ThemeKey;

    #[test]
    fn default_font_of_eeschema_json() {
        let dir = std::env::temp_dir().join(format!("berc-eeschema-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(default_font_in(&dir), None);
        std::fs::write(
            dir.join("eeschema.json"),
            r#"{"appearance": {"default_font": "IBM Plex Sans", "show_hidden_pins": false}}"#,
        )
        .unwrap();
        assert_eq!(default_font_in(&dir).as_deref(), Some("IBM Plex Sans"));
        std::fs::write(dir.join("eeschema.json"), r#"{"appearance": {}}"#).unwrap();
        assert_eq!(default_font_in(&dir), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Where `kicad-cli` 10 took `${KICAD_USER_TEMPLATE_DIR}` from with `KICAD_DOCUMENTS_HOME` set
    #[test]
    fn the_users_templates_are_beside_the_other_documents_of_kicad() {
        let set = |k: &str| match k {
            "KICAD_DOCUMENTS_HOME" => Some("/docs".into()),
            "HOME" => Some("/home/u".into()),
            _ => None,
        };
        let dirs = user_template_dirs(&set);
        assert_eq!(dirs[0], Path::new("/docs/kicad/10.0/template"));
        assert_eq!(dirs.len(), VERSIONS.len());
        let plain = user_template_dirs(&|k| (k == "HOME").then(|| "/home/u".into()));
        assert_eq!(
            plain[0],
            Path::new("/home/u/.local/share/kicad/10.0/template")
        );
    }

    #[test]
    fn the_chosen_theme_is_read_from_the_colours_beside_it() {
        let dir = std::env::temp_dir().join(format!("berc-theme-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("colors")).unwrap();
        let choose = |name: &str| {
            let text = format!(r#"{{"appearance": {{"color_theme": "{name}"}}}}"#);
            std::fs::write(dir.join("eeschema.json"), text).unwrap();
            theme_in(&dir).unwrap()
        };
        assert_eq!(theme_in(&dir), None);
        let own = r#"{"meta": {"name": "Mine"}, "schematic": {"wire": "rgb(1, 2, 3)"}}"#;
        std::fs::write(dir.join("colors/mine.json"), own).unwrap();
        let mine = choose("mine");
        assert_eq!((mine.theme.name.as_str(), mine.problem), ("Mine", None));
        let wire = mine.theme.colour(ThemeKey::Wire).unwrap();
        assert_eq!((wire.r, wire.g, wire.b), (1, 2, 3));
        assert!(mine.theme.colour(ThemeKey::Bus).is_some());
        assert_eq!(choose("_builtin_classic").theme.name, "KiCad Classic");
        for name in ["gone", "../colors/mine"] {
            let chosen = choose(name);
            assert_eq!(chosen.theme, kicad_default());
            assert!(chosen.problem.unwrap().contains(name));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
