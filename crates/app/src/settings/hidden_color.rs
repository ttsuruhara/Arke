//! The color of hidden items' names (fork: `docs/fork/hidden-file-color.md`).

use serde::{Deserialize, Serialize};

use super::Accent;

/// The name color of items with the Hidden attribute. Stored as a string: `"default"` (the
/// theme's subtle text, as before) or `"#rrggbb"`, the same in every theme. Anything else falls
/// back to the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub(crate) enum HiddenColor {
    #[default]
    Default,
    /// 0xRRGGBB
    Color(u32),
}

impl HiddenColor {
    /// The chosen color, `None` for the theme's own.
    pub(crate) const fn color(self) -> Option<u32> {
        match self {
            Self::Default => None,
            Self::Color(color) => Some(color & 0x00ff_ffff),
        }
    }
}

impl From<String> for HiddenColor {
    fn from(text: String) -> Self {
        Accent::parse_hex(&text).map_or(Self::Default, |color| Self::Color(color & 0x00ff_ffff))
    }
}

impl From<HiddenColor> for String {
    fn from(color: HiddenColor) -> Self {
        match color {
            HiddenColor::Default => "default".into(),
            HiddenColor::Color(color) => Accent::hex(color).to_ascii_lowercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::HiddenColor;
    use crate::settings::{Settings, parse_settings};

    fn read(json: &[u8]) -> Settings {
        parse_settings(json, Path::new("settings.json")).unwrap()
    }

    /// Settings without the key (new ones, or from before it) keep the theme's color, and save it
    /// as `"default"`.
    #[test]
    fn a_missing_key_is_the_default_and_saves_as_default() {
        let s = read(br#"{"show_hidden": true}"#);
        assert_eq!(s.hidden_file_color, HiddenColor::Default);
        assert_eq!(Settings::default().hidden_file_color, HiddenColor::Default);
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["hidden_file_color"], "default");
    }

    /// A color is kept as is and saved as six lowercase digits.
    #[test]
    fn a_color_round_trips_as_lowercase_hex() {
        let s = read(br##"{"hidden_file_color": "#FFCC66"}"##);
        assert_eq!(s.hidden_file_color, HiddenColor::Color(0x00ff_cc66));
        assert_eq!(s.hidden_file_color.color(), Some(0x00ff_cc66));
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["hidden_file_color"], "#ffcc66");
        let again = read(&serde_json::to_vec(&s).unwrap());
        assert_eq!(again.hidden_file_color, HiddenColor::Color(0x00ff_cc66));
    }

    /// A value this version can't read (a word, a number) puts only this setting back to its
    /// default: the others in the file still load.
    #[test]
    fn an_unreadable_value_resets_only_this_setting() {
        for value in [r#""invalid""#, "123", "true", r##""#12GG34""##] {
            let json = format!(
                r#"{{"hidden_file_color": {value}, "show_hidden": true, "ui_scale": 120}}"#
            );
            let s = read(json.as_bytes());
            assert_eq!(s.hidden_file_color, HiddenColor::Default, "{value}");
            assert!(s.show_hidden, "{value}: the other settings load");
            assert_eq!(s.ui_scale, 120, "{value}");
        }
    }
}
