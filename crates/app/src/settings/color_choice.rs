// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Colors the user may pick in place of the theme's own (fork): the name color of hidden items
//! (`docs/fork/hidden-file-color.md`) and the Details header and its column dividers
//! (`docs/fork/details-column-appearance.md`), and the search boxes' fill and text
//! (`docs/fork/search-box-color.md`), and the tab area's background
//! (`docs/fork/tab-area-color.md`), plus file selection opacity and the file list's hover
//! (`docs/fork/file-hover-color.md`).

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use super::Accent;

/// Only percentages offered by the dropdown can be saved. Unknown values fall back
/// to the theme (JSON null) through the lenient settings reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Option<u8>")]
pub(crate) struct SelectionOpacity(Option<u8>);

impl SelectionOpacity {
    pub(crate) const OPTIONS: [Self; 6] = [
        Self(None),
        Self(Some(10)),
        Self(Some(12)),
        Self(Some(15)),
        Self(Some(20)),
        Self(Some(25)),
    ];

    pub(crate) const fn percent(self) -> Option<u8> {
        self.0
    }
}

impl TryFrom<Option<u8>> for SelectionOpacity {
    type Error = &'static str;

    fn try_from(value: Option<u8>) -> Result<Self, Self::Error> {
        let choice = Self(value);
        Self::OPTIONS
            .contains(&choice)
            .then_some(choice)
            .ok_or("unknown file selection opacity")
    }
}

/// The file list's hover opacity: only the percentages offered by the dropdown can be saved.
/// Unknown values fall back to the theme (JSON null) through the lenient settings reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Option<u8>")]
pub(crate) struct HoverOpacity(Option<u8>);

impl HoverOpacity {
    pub(crate) const OPTIONS: [Self; 5] = [
        Self(None),
        Self(Some(6)),
        Self(Some(8)),
        Self(Some(10)),
        Self(Some(12)),
    ];

    pub(crate) const fn percent(self) -> Option<u8> {
        self.0
    }
}

impl TryFrom<Option<u8>> for HoverOpacity {
    type Error = &'static str;

    fn try_from(value: Option<u8>) -> Result<Self, Self::Error> {
        let choice = Self(value);
        Self::OPTIONS
            .contains(&choice)
            .then_some(choice)
            .ok_or("unknown file hover opacity")
    }
}

/// The sidebar's hover opacity (fork: `docs/fork/sidebar-hover-color.md`): as [`HoverOpacity`],
/// with stronger ones too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Option<u8>")]
pub(crate) struct SidebarHoverOpacity(Option<u8>);

impl SidebarHoverOpacity {
    pub(crate) const OPTIONS: [Self; 7] = [
        Self(None),
        Self(Some(6)),
        Self(Some(8)),
        Self(Some(10)),
        Self(Some(12)),
        Self(Some(20)),
        Self(Some(25)),
    ];

    pub(crate) const fn percent(self) -> Option<u8> {
        self.0
    }
}

impl TryFrom<Option<u8>> for SidebarHoverOpacity {
    type Error = &'static str;

    fn try_from(value: Option<u8>) -> Result<Self, Self::Error> {
        let choice = Self(value);
        Self::OPTIONS
            .contains(&choice)
            .then_some(choice)
            .ok_or("unknown sidebar hover opacity")
    }
}

/// The hover color of the file list, or of the sidebar's places: the theme's (`"default"`), the accent (`"accent"`) or a chosen
/// one (`"#rrggbb"`, the same in every theme). Any other text falls back to the theme's; another
/// type does too, through the lenient settings reader.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum HoverColor {
    #[default]
    Default,
    Accent,
    /// 0xRRGGBB
    Color(u32),
}

impl HoverColor {
    /// The chosen color, `None` for the theme's or the accent.
    pub(crate) const fn color(self) -> Option<u32> {
        match self {
            Self::Color(color) => Some(color & 0x00ff_ffff),
            Self::Default | Self::Accent => None,
        }
    }

    /// How the theme draws it.
    pub(crate) const fn tint(self) -> crate::theme::HoverTint {
        match self {
            Self::Default => crate::theme::HoverTint::Theme,
            Self::Accent => crate::theme::HoverTint::Accent,
            Self::Color(color) => crate::theme::HoverTint::Color(color & 0x00ff_ffff),
        }
    }
}

impl From<String> for HoverColor {
    fn from(text: String) -> Self {
        if text.trim().eq_ignore_ascii_case("accent") {
            return Self::Accent;
        }
        Accent::parse_hex(&text).map_or(Self::Default, Self::Color)
    }
}

impl From<HoverColor> for String {
    fn from(color: HoverColor) -> Self {
        match color {
            HoverColor::Default => "default".into(),
            HoverColor::Accent => "accent".into(),
            HoverColor::Color(color) => Accent::hex(color).to_ascii_lowercase(),
        }
    }
}

impl Serialize for HoverColor {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&String::from(*self))
    }
}

impl<'de> Deserialize<'de> for HoverColor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

/// The theme's own color or a chosen one. Stored as a string: the theme's own as `"default"`
/// (`"auto"` with `AUTO`, for a color the theme works out, such as the dividers'), a chosen one as
/// `"#rrggbb"`, the same in every theme. Anything else falls back to the theme's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ColorChoice<const AUTO: bool = false> {
    #[default]
    Default,
    /// 0xRRGGBB
    Color(u32),
}

/// The name color of items with the Hidden attribute.
pub(crate) type HiddenColor = ColorChoice;
/// The Details header's background or text color.
pub(crate) type HeaderColor = ColorChoice;
/// The color of the lines between the Details header's columns.
pub(crate) type DividerColor = ColorChoice<true>;
/// The search boxes' fill or text color.
pub(crate) type SearchBoxColor = ColorChoice;
/// The background of the tabs, in the sidebar or on top.
pub(crate) type TabAreaColor = ColorChoice;

impl<const AUTO: bool> ColorChoice<AUTO> {
    /// The chosen color, `None` for the theme's own.
    pub(crate) const fn color(self) -> Option<u32> {
        match self {
            Self::Default => None,
            Self::Color(color) => Some(color & 0x00ff_ffff),
        }
    }

    /// `color` as a choice: `None` is the theme's own.
    pub(crate) const fn of(color: Option<u32>) -> Self {
        match color {
            None => Self::Default,
            Some(color) => Self::Color(color & 0x00ff_ffff),
        }
    }

    fn word() -> &'static str {
        if AUTO { "auto" } else { "default" }
    }
}

impl<const AUTO: bool> From<String> for ColorChoice<AUTO> {
    fn from(text: String) -> Self {
        Self::of(Accent::parse_hex(&text))
    }
}

impl<const AUTO: bool> From<ColorChoice<AUTO>> for String {
    fn from(color: ColorChoice<AUTO>) -> Self {
        match color {
            ColorChoice::Default => ColorChoice::<AUTO>::word().into(),
            ColorChoice::Color(color) => Accent::hex(color).to_ascii_lowercase(),
        }
    }
}

impl<const AUTO: bool> Serialize for ColorChoice<AUTO> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&String::from(*self))
    }
}

impl<'de, const AUTO: bool> Deserialize<'de> for ColorChoice<AUTO> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer).map(Self::from)
    }
}

/// A switch that is on unless turned off. On its own type so a value this version can't read puts
/// it back on, not off (`lenient` settings fall back to their type's default).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(crate) struct OnByDefault(pub(crate) bool);

impl Default for OnByDefault {
    fn default() -> Self {
        Self(true)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{
        DividerColor, HeaderColor, HiddenColor, HoverColor, OnByDefault, SearchBoxColor,
        TabAreaColor,
    };
    use crate::settings::Settings;
    use crate::settings::file::parse_settings;

    fn read(json: &[u8]) -> Settings {
        parse_settings(json, Path::new("settings.json")).unwrap()
    }

    #[test]
    fn file_selection_opacity_round_trips_only_the_offered_percentages() {
        let key = "file_selection_opacity";
        let old = read(b"{}");
        assert_eq!(old.file_selection_opacity.percent(), None);
        assert!(
            serde_json::to_value(old)
                .unwrap()
                .get(key)
                .unwrap()
                .is_null()
        );
        for pct in [10, 12, 15, 20, 25] {
            let s = read(format!(r#"{{"{key}":{pct}}}"#).as_bytes());
            assert_eq!(s.file_selection_opacity.percent(), Some(pct));
            assert_eq!(serde_json::to_value(&s).unwrap()[key], pct);
            assert_eq!(
                read(&serde_json::to_vec(&s).unwrap()).file_selection_opacity,
                s.file_selection_opacity
            );
        }
        for value in ["null", "17", "30", "-5", r#""15""#, "1.5", "true"] {
            let s = read(format!(r#"{{"{key}":{value},"ui_scale":120}}"#).as_bytes());
            assert_eq!(s.file_selection_opacity.percent(), None, "{value}");
            assert_eq!(s.ui_scale, 120);
        }
    }

    #[test]
    fn file_hover_opacity_round_trips_only_the_offered_percentages() {
        let key = "file_hover_opacity";
        let old = read(b"{}");
        assert_eq!(old.file_hover_opacity.percent(), None);
        assert!(
            serde_json::to_value(old)
                .unwrap()
                .get(key)
                .unwrap()
                .is_null()
        );
        for pct in [6, 8, 10, 12] {
            let s = read(format!(r#"{{"{key}":{pct}}}"#).as_bytes());
            assert_eq!(s.file_hover_opacity.percent(), Some(pct));
            assert_eq!(serde_json::to_value(&s).unwrap()[key], pct);
            assert_eq!(
                read(&serde_json::to_vec(&s).unwrap()).file_hover_opacity,
                s.file_hover_opacity
            );
        }
        for value in ["null", "3", "15", "-5", r#""8""#, "8.5", "true"] {
            let s = read(format!(r#"{{"{key}":{value},"ui_scale":120}}"#).as_bytes());
            assert_eq!(s.file_hover_opacity.percent(), None, "{value}");
            assert_eq!(s.ui_scale, 120);
        }
    }

    #[test]
    fn file_hover_color_reads_default_accent_and_colors() {
        let key = "file_hover_color";
        let old = read(b"{}");
        assert_eq!(old.file_hover_color, HoverColor::Default);
        assert_eq!(serde_json::to_value(&old).unwrap()[key], "default");
        for (value, color, saved) in [
            (r#""default""#, HoverColor::Default, "default"),
            (r#""accent""#, HoverColor::Accent, "accent"),
            (r##""#FFCC66""##, HoverColor::Color(0x00ff_cc66), "#ffcc66"),
        ] {
            let s = read(format!(r#"{{"{key}":{value}}}"#).as_bytes());
            assert_eq!(s.file_hover_color, color, "{value}");
            assert_eq!(serde_json::to_value(&s).unwrap()[key], saved);
            assert_eq!(
                read(&serde_json::to_vec(&s).unwrap()).file_hover_color,
                color
            );
        }
        for value in [r#""invalid""#, r##""#12GG""##, "123", "null", "true"] {
            let s = read(format!(r#"{{"{key}":{value},"ui_scale":120}}"#).as_bytes());
            assert_eq!(s.file_hover_color, HoverColor::Default, "{value}");
            assert_eq!(s.ui_scale, 120, "{value}");
        }
    }

    /// The sidebar's hover is saved under its own keys, apart from the file list's, and a value
    /// that can't be read puts back that one alone.
    #[test]
    fn sidebar_hover_is_saved_apart_from_the_file_lists() {
        let old = read(br#"{"file_hover_opacity":10,"file_hover_color":"accent"}"#);
        assert_eq!(old.sidebar_hover_opacity.percent(), None);
        assert_eq!(old.sidebar_hover_color, HoverColor::Default);

        let s = read(br##"{"sidebar_hover_opacity":12,"sidebar_hover_color":"#FFCC66"}"##);
        assert_eq!(s.sidebar_hover_opacity.percent(), Some(12));
        assert_eq!(s.sidebar_hover_color, HoverColor::Color(0x00ff_cc66));
        assert_eq!(s.file_hover_opacity.percent(), None);
        assert_eq!(s.file_hover_color, HoverColor::Default);
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["sidebar_hover_opacity"], 12);
        assert_eq!(saved["sidebar_hover_color"], "#ffcc66");

        for pct in [6, 8, 10, 12, 20, 25] {
            let s = read(format!(r#"{{"sidebar_hover_opacity":{pct}}}"#).as_bytes());
            assert_eq!(s.sidebar_hover_opacity.percent(), Some(pct));
        }
        let s = read(br#"{"file_hover_opacity":20}"#);
        assert_eq!(s.file_hover_opacity.percent(), None, "the sidebar's alone");

        let s = read(br#"{"sidebar_hover_opacity":7,"sidebar_hover_color":"accent"}"#);
        assert_eq!(s.sidebar_hover_opacity.percent(), None);
        assert_eq!(s.sidebar_hover_color, HoverColor::Accent);
        let s = read(br#"{"sidebar_hover_opacity":8,"sidebar_hover_color":"invalid"}"#);
        assert_eq!(s.sidebar_hover_opacity.percent(), Some(8));
        assert_eq!(s.sidebar_hover_color, HoverColor::Default);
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

    /// From before the Details header's colors: the theme's header, with the dividers on in their
    /// automatic color. Saved as `"default"`, `true` and `"auto"`.
    #[test]
    fn the_header_starts_as_the_theme_draws_it_with_dividers_on() {
        let s = read(br#"{"show_hidden": true}"#);
        assert_eq!(s.detail_header_background, HeaderColor::Default);
        assert_eq!(s.detail_header_foreground, HeaderColor::Default);
        assert_eq!(s.detail_column_dividers, OnByDefault(true));
        assert_eq!(s.detail_column_divider_color, DividerColor::Default);
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["detail_header_background"], "default");
        assert_eq!(saved["detail_header_foreground"], "default");
        assert_eq!(saved["detail_column_dividers"], true);
        assert_eq!(saved["detail_column_divider_color"], "auto");
    }

    /// Each of the header's settings is read and saved on its own; turning the dividers off keeps
    /// their color.
    #[test]
    fn the_header_settings_round_trip_on_their_own() {
        let s = read(
            br##"{"detail_header_background": "#30343B", "detail_header_foreground": "default",
                 "detail_column_dividers": false, "detail_column_divider_color": "#ABCDEF"}"##,
        );
        assert_eq!(s.detail_header_background, HeaderColor::Color(0x0030_343b));
        assert_eq!(s.detail_header_foreground, HeaderColor::Default);
        assert_eq!(s.detail_column_dividers, OnByDefault(false));
        assert_eq!(
            s.detail_column_divider_color,
            DividerColor::Color(0x00ab_cdef)
        );
        let again = read(&serde_json::to_vec(&s).unwrap());
        assert_eq!(again.detail_header_background, s.detail_header_background);
        assert_eq!(again.detail_column_dividers, OnByDefault(false));
        assert_eq!(
            again.detail_column_divider_color,
            s.detail_column_divider_color
        );
    }

    /// A value that can't be read puts back only that setting: the dividers on, a color to the
    /// theme's.
    #[test]
    fn an_unreadable_header_value_resets_only_that_setting() {
        let s = read(
            br##"{"detail_header_background": 5, "detail_header_foreground": "#e0e3e8",
                 "detail_column_dividers": "no", "detail_column_divider_color": true,
                 "ui_scale": 120}"##,
        );
        assert_eq!(s.detail_header_background, HeaderColor::Default);
        assert_eq!(s.detail_header_foreground, HeaderColor::Color(0x00e0_e3e8));
        assert_eq!(s.detail_column_dividers, OnByDefault(true));
        assert_eq!(s.detail_column_divider_color, DividerColor::Default);
        assert_eq!(s.ui_scale, 120);
    }

    /// From before the search boxes' colors: the theme's, saved as `"default"`. Each color is read
    /// and saved on its own; one that can't be read puts back only that setting.
    #[test]
    fn the_search_box_colors_are_the_themes_until_chosen() {
        let s = read(br#"{"show_hidden": true}"#);
        assert_eq!(s.search_box_background, SearchBoxColor::Default);
        assert_eq!(s.search_box_foreground, SearchBoxColor::Default);
        assert_eq!(
            serde_json::to_value(&s).unwrap()["search_box_foreground"],
            "default"
        );
        assert_eq!(
            serde_json::to_value(&s).unwrap()["search_box_background"],
            "default"
        );

        let s =
            read(br##"{"search_box_background": "#30343B", "search_box_foreground": "#F0F0F0"}"##);
        assert_eq!(s.search_box_background, SearchBoxColor::Color(0x0030_343b));
        assert_eq!(s.search_box_foreground, SearchBoxColor::Color(0x00f0_f0f0));
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["search_box_background"], "#30343b");
        assert_eq!(saved["search_box_foreground"], "#f0f0f0");

        let s = read(
            br##"{"search_box_background": 5, "search_box_foreground": "#f0f0f0", "ui_scale": 120}"##,
        );
        assert_eq!(s.search_box_background, SearchBoxColor::Default);
        assert_eq!(s.search_box_foreground, SearchBoxColor::Color(0x00f0_f0f0));
        assert_eq!(s.ui_scale, 120);
    }

    /// From before the tab area's color: none, saved as `"default"`. One that can't be read puts
    /// back only that setting.
    #[test]
    fn the_tab_area_has_no_color_until_chosen() {
        let s = read(br#"{"show_hidden": true}"#);
        assert_eq!(s.tab_area_background, TabAreaColor::Default);
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["tab_area_background"], "default");

        let s = read(br##"{"tab_area_background": "#30343B"}"##);
        assert_eq!(s.tab_area_background, TabAreaColor::Color(0x0030_343b));
        let saved = serde_json::to_value(&s).unwrap();
        assert_eq!(saved["tab_area_background"], "#30343b");

        let s = read(br#"{"tab_area_background": 5, "ui_scale": 120}"#);
        assert_eq!(s.tab_area_background, TabAreaColor::Default);
        assert_eq!(s.ui_scale, 120);
    }
}
