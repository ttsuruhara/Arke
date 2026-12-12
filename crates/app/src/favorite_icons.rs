//! Icons the user chose for favorites in Arke: one of Arke's own, or a picture, `.ico` or
//! program file. Kept in Arke's settings only: a folder's `desktop.ini` is never written, so the
//! choice works on network shares and read-only folders, and other PCs and Explorer don't see it.
//! A chosen icon comes before the folder's own (`desktop.ini`), which comes before the default.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rust_i18n::t;
use serde::{Deserialize, Deserializer, Serialize};

use crate::assets::Icon;
use crate::settings::Settings;

/// The icon chosen for one favorite.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum FavoriteIcon {
    /// One of Arke's own icons, by its name in [`BUILT_IN`].
    BuiltIn(String),
    /// A file whose picture or icon is shown. Its modified time and size as when it was chosen:
    /// they are part of the cache's key, so a file changed and chosen again isn't shown as it was.
    File {
        path: PathBuf,
        modified: Option<SystemTime>,
        size: u64,
    },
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

/// The files the file dialog offers: pictures Arke decodes itself, and `.ico` and programs,
/// whose icon Windows gives. Not `.dll`: one holds many icons, and Windows' own pick of one
/// is rarely the one wanted.
pub(crate) const FILE_PATTERNS: &str = "*.ico;*.exe;*.png;*.jpg;*.jpeg;*.gif;*.bmp;*.webp";

/// Whether the chosen file is shown as a picture (decoded by Arke) rather than by its icon.
pub(crate) fn is_picture_file(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| {
            ["png", "jpg", "jpeg", "gif", "bmp", "webp"]
                .iter()
                .any(|known| ext.eq_ignore_ascii_case(known))
        })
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

/// The built-in icon saved as `name`, if this version knows it.
pub(crate) fn built_in(name: &str) -> Option<Icon> {
    BUILT_IN
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, icon)| *icon)
}

impl Settings {
    /// The icon chosen in Arke for the favorite at `path`, if any.
    pub(crate) fn favorite_icon(&self, path: &Path) -> Option<&FavoriteIcon> {
        self.favorite_icons.0.get(&crate::place_names::key(path))
    }

    /// The built-in icon chosen for the favorite at `path`, if that is what was chosen.
    pub(crate) fn favorite_glyph(&self, path: &Path) -> Option<Icon> {
        match self.favorite_icon(path)? {
            FavoriteIcon::BuiltIn(name) => built_in(name),
            FavoriteIcon::File { .. } => None,
        }
    }

    /// Chooses the icon of the favorite at `path`; `None` brings back the folder's own.
    pub(crate) fn set_favorite_icon(&mut self, path: &Path, icon: Option<FavoriteIcon>) {
        let key = crate::place_names::key(path);
        match icon {
            Some(icon) => {
                self.favorite_icons.0.insert(key, icon);
            }
            None => {
                self.favorite_icons.0.remove(&key);
            }
        }
    }

    /// Chooses one of [`BUILT_IN`] for the favorite at `path`.
    pub(crate) fn set_favorite_glyph(&mut self, path: &Path, icon: Icon) {
        if let Some(name) = built_in_name(icon) {
            self.set_favorite_icon(path, Some(FavoriteIcon::BuiltIn(name.to_owned())));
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
            settings.favorite_icon(&p("C:\\Work")),
            Some(&FavoriteIcon::BuiltIn("music".to_owned()))
        );
        settings.set_favorite_icon(&p("C:\\Work"), None);
        assert_eq!(settings.favorite_icon(&p("C:\\Work")), None);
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
        settings.set_favorite_icon(&p("C:\\Work"), Some(FavoriteIcon::BuiltIn("rocket".into())));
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
            Some(&FavoriteIcon::File {
                path: p("C:\\icons\\cat.png"),
                modified: None,
                size: 10
            })
        );
    }

    #[test]
    fn pictures_are_told_from_icon_files() {
        assert!(is_picture_file(&p("C:\\a\\cat.PNG")));
        assert!(is_picture_file(&p("C:\\a\\cat.jpeg")));
        assert!(!is_picture_file(&p("C:\\a\\app.exe")));
        assert!(!is_picture_file(&p("C:\\a\\folder.ico")));
    }
}
