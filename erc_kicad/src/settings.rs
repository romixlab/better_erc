//! KiCad's own preferences the checks follow: the font eeschema draws a text in that names none.

use crate::libtable::config_dirs;
use std::io::Read;
use std::path::Path;

/// The largest `eeschema.json` read
const EESCHEMA_JSON_BYTES_MAX: u64 = 4 << 20;

/// eeschema's default font (`appearance.default_font` of `eeschema.json`) of the newest KiCad whose configuration
/// has one (`$KICAD_CONFIG_HOME/<version>` or the platform's, as [`crate::libtable::kicad_config_dir`]); `None`
/// without one. `KiCad Font` is KiCad's stroke font.
pub fn default_font() -> Option<String> {
    config_dirs(&|k| std::env::var_os(k))
        .iter()
        .find_map(|d| default_font_in(d))
}

/// The default font of the `eeschema.json` in `dir`, when it is there and says one
pub fn default_font_in(dir: &Path) -> Option<String> {
    let file = std::fs::File::open(dir.join("eeschema.json")).ok()?;
    let mut text = String::new();
    file.take(EESCHEMA_JSON_BYTES_MAX)
        .read_to_string(&mut text)
        .ok()?;
    let json: serde_json::Value = serde_json::from_str(&text).ok()?;
    let font = json["appearance"]["default_font"].as_str()?.trim();
    (!font.is_empty()).then(|| font.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
