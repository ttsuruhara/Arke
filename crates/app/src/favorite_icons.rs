// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The icons the user chose for favorites, as Arke's settings keep them: a picture, icon file or
//! program (#1205, `media/chosen.rs`), or, in this personal fork, one of Arke's own icons. A folder's
//! `desktop.ini` is never written. A chosen icon comes before the folder's own (`desktop.ini`),
//! which comes before the default.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rust_i18n::t;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::assets::Icon;
use crate::settings::Settings;

/// The icon chosen for one favorite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FavoriteIcon {
    /// One of Arke's own icons, by its name in [`BUILT_IN`].
    BuiltIn(String),
    /// A file whose picture or icon is shown.
    Picture(PathBuf),
}

impl FavoriteIcon {
    /// The file whose picture or icon is shown, if that is what was chosen.
    pub(crate) fn picture(&self) -> Option<&Path> {
        match self {
            Self::Picture(path) => Some(path),
            Self::BuiltIn(_) => None,
        }
    }
}

/// How an icon is written: as this fork's builds up to Arke 0.14.2 did, so going back to one keeps
/// it. They noted the file's modified time and size too, which nothing needs now.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Saved {
    BuiltIn(String),
    File {
        path: PathBuf,
        modified: Option<std::time::SystemTime>,
        size: u64,
    },
}

/// An icon as read: as [`Saved`], or the picture's path alone, as Arke itself has it since 0.15.
#[derive(Deserialize)]
#[serde(untagged)]
enum Read {
    Path(PathBuf),
    Saved(Saved),
}

impl Serialize for FavoriteIcon {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.clone() {
            Self::BuiltIn(name) => Saved::BuiltIn(name),
            Self::Picture(path) => Saved::File {
                path,
                modified: None,
                size: 0,
            },
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for FavoriteIcon {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Ok(match Read::deserialize(deserializer)? {
            Read::Path(path) | Read::Saved(Saved::File { path, .. }) => Self::Picture(path),
            Read::Saved(Saved::BuiltIn(name)) => Self::BuiltIn(name),
        })
    }
}

/// Arke's own icons a favorite can take, by the name they are saved under. The names stay as
/// they are once released: a saved choice is found by its name.
pub(crate) const BUILT_IN: [(&str, Icon); 14] = [
    ("folder", Icon::Folder),
    ("home", Icon::KfHome),
    ("user", Icon::KfUser),
    ("desktop", Icon::KfDesktop),
    ("downloads", Icon::KfDownload),
    ("documents", Icon::KfDocuments),
    ("pictures", Icon::KfPictures),
    ("music", Icon::KfMusic),
    ("videos", Icon::KfVideos),
    ("drive", Icon::Drive),
    ("net_drive", Icon::NetDrive),
    ("cloud", Icon::Cloud),
    ("terminal", Icon::Terminal),
    ("phone", Icon::Phone),
];

/// What a built-in icon is called in the menu.
pub(crate) fn built_in_label(icon: Icon) -> String {
    match icon {
        Icon::KfHome => t!("home.title"),
        Icon::KfUser => t!("sidebar.icon_user"),
        Icon::KfDesktop => t!("place.desktop"),
        Icon::KfDownload => t!("place.downloads"),
        Icon::KfDocuments => t!("place.documents"),
        Icon::KfPictures => t!("place.pictures"),
        Icon::KfMusic => t!("place.music"),
        Icon::KfVideos => t!("place.videos"),
        Icon::Drive => t!("sidebar.icon_drive"),
        Icon::NetDrive => t!("sidebar.icon_net_drive"),
        Icon::Cloud => t!("sidebar.icon_cloud"),
        Icon::Terminal => t!("sidebar.icon_terminal"),
        Icon::Phone => t!("sidebar.icon_phone"),
        _ => t!("sidebar.icon_folder"),
    }
    .into_owned()
}

/// The name a built-in icon is saved under, if it is one of [`BUILT_IN`].
fn built_in_name(icon: Icon) -> Option<&'static str> {
    BUILT_IN
        .iter()
        .find(|(_, i)| *i == icon)
        .map(|(name, _)| *name)
}

/// Chosen icons by the favorite's [`crate::place_names::key`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub(crate) struct FavoriteIcons(BTreeMap<String, FavoriteIcon>);

/// An entry this version can't read (a kind of icon a later version added, or a hand edit) is
/// left out with a warning: the other favorites keep theirs, and the file is read.
impl<'de> Deserialize<'de> for FavoriteIcons {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = BTreeMap::<String, serde_json::Value>::deserialize(deserializer)?;
        Ok(Self(
            raw.into_iter()
                .filter_map(|(key, value)| match FavoriteIcon::deserialize(&value) {
                    Ok(icon) => Some((key, icon)),
                    Err(err) => {
                        log::warn!(
                            "settings: the icon of favorite {key} is {value}; left out ({err})"
                        );
                        None
                    }
                })
                .collect(),
        ))
    }
}

impl FavoriteIcons {
    pub(crate) fn insert(&mut self, key: String, icon: FavoriteIcon) {
        self.0.insert(key, icon);
    }

    pub(crate) fn remove(&mut self, key: &str) -> Option<FavoriteIcon> {
        self.0.remove(key)
    }

    pub(crate) fn extend(&mut self, icons: impl IntoIterator<Item = (String, FavoriteIcon)>) {
        self.0.extend(icons);
    }

    /// The files chosen as icons, to follow the ones Arke renames.
    pub(crate) fn pictures_mut(&mut self) -> impl Iterator<Item = &mut PathBuf> {
        self.0.values_mut().filter_map(|icon| match icon {
            FavoriteIcon::Picture(path) => Some(path),
            FavoriteIcon::BuiltIn(_) => None,
        })
    }
}

/// The built-in icon saved as `name`, if this version knows it.
fn built_in(name: &str) -> Option<Icon> {
    BUILT_IN
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, icon)| *icon)
}

impl Settings {
    /// The icon chosen for the favorite at `path`, a picture or one of Arke's own.
    pub(crate) fn chosen_icon(&self, path: &Path) -> Option<&FavoriteIcon> {
        if self.favorite_icons.0.is_empty() {
            return None;
        }
        self.favorite_icons.0.get(&crate::place_names::key(path))
    }

    /// The built-in icon chosen for the favorite at `path`, if that is what was chosen.
    pub(crate) fn favorite_glyph(&self, path: &Path) -> Option<Icon> {
        match self.chosen_icon(path)? {
            FavoriteIcon::BuiltIn(name) => built_in(name),
            FavoriteIcon::Picture(_) => None,
        }
    }

    /// Chooses the icon of the favorite at `path`; `None` brings back the one it has without.
    pub(crate) fn choose_icon(&mut self, path: &Path, icon: Option<FavoriteIcon>) {
        let key = crate::place_names::key(path);
        match icon {
            Some(icon) => self.favorite_icons.insert(key, icon),
            None => {
                self.favorite_icons.remove(&key);
            }
        }
    }

    /// Chooses one of [`BUILT_IN`] for the favorite at `path`.
    pub(crate) fn set_favorite_glyph(&mut self, path: &Path, icon: Icon) {
        if let Some(name) = built_in_name(icon) {
            self.choose_icon(path, Some(FavoriteIcon::BuiltIn(name.to_owned())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn a_built_in_icon_is_kept_by_its_name() {
        let mut settings = Settings::default();
        settings.set_favorite_glyph(&p("C:\\Work"), Icon::KfMusic);
        assert_eq!(settings.favorite_glyph(&p("C:\\Work")), Some(Icon::KfMusic));
        assert_eq!(
            settings.chosen_icon(&p("C:\\Work")),
            Some(&FavoriteIcon::BuiltIn("music".to_owned()))
        );
        settings.set_favorite_icon(&p("C:\\Work"), None);
        assert_eq!(settings.chosen_icon(&p("C:\\Work")), None);
        assert!(settings.favorite_icons.0.is_empty());
    }

    #[test]
    fn every_built_in_icon_has_its_own_name() {
        for (ix, (name, icon)) in BUILT_IN.iter().enumerate() {
            assert!(
                BUILT_IN[ix + 1..]
                    .iter()
                    .all(|(n, i)| n != name && i != icon),
                "{name} is listed twice"
            );
        }
    }

    #[test]
    fn an_unknown_built_in_name_shows_the_folders_own_icon() {
        let mut settings = Settings::default();
        settings.choose_icon(&p("C:\\Work"), Some(FavoriteIcon::BuiltIn("rocket".into())));
        assert_eq!(settings.favorite_glyph(&p("C:\\Work")), None);
    }

    #[test]
    fn an_entry_this_version_cant_read_is_left_out_alone() {
        let icons: FavoriteIcons = serde_json::from_value(serde_json::json!({
            "c:\\work": {"built_in": "music"},
            "c:\\games": {"sticker": 3},
            "c:\\photos": {"file": {"path": "C:\\icons\\cat.png", "modified": null, "size": 10}},
        }))
        .unwrap();
        assert_eq!(icons.0.len(), 2);
        assert_eq!(
            icons.0.get("c:\\photos"),
            Some(&FavoriteIcon::Picture(p("C:\\icons\\cat.png")))
        );
    }

    /// Files chosen in builds of this fork before Arke 0.15 are read, as are Arke's own settings,
    /// and what is written is what those builds read.
    #[test]
    fn icons_are_read_and_written_as_before() {
        let old = serde_json::json!({
            "c:\\photos": {"file": {
                "path": "C:\\icons\\cat.png",
                "modified": {"secs_since_epoch": 1_700_000_000, "nanos_since_epoch": 5},
                "size": 10,
            }},
            "c:\\work": {"built_in": "music"},
        });
        let icons: FavoriteIcons = serde_json::from_value(old).unwrap();
        let own: FavoriteIcons =
            serde_json::from_value(serde_json::json!({"c:\\photos": "C:\\icons\\cat.png"}))
                .unwrap();
        assert_eq!(icons.0.get("c:\\photos"), own.0.get("c:\\photos"));
        assert_eq!(
            serde_json::to_value(&icons).unwrap(),
            serde_json::json!({
                "c:\\photos": {"file": {"path": "C:\\icons\\cat.png", "modified": null, "size": 0}},
                "c:\\work": {"built_in": "music"},
            })
        );
        assert_eq!(
            serde_json::from_value::<FavoriteIcons>(serde_json::to_value(&icons).unwrap()).unwrap(),
            icons
        );
    }
}
