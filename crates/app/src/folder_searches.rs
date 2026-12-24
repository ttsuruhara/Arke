// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! What was searched for in each folder, offered again by the search panel of that folder
//! (`explorer/recent_searches.rs`). Not to be confused with `search_history.rs`, which holds the
//! items opened, for ranking.
//!
//! Local only: `%APPDATA%\Arke\folder_searches.json`, next to the settings but not inside them,
//! like `folder_views.rs`: it holds this computer's paths, so it stays out of settings export and
//! backups. Settings › Search turns it off (nothing is recorded or shown) and clears it.
//!
//! The file is only read and written on background threads: read at startup, written after a short
//! pause that merges a burst of changes. What the user removes is written at once.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{App, AppContext, Context, Entity, Global, Subscription, Task};
use serde::{Deserialize, Serialize};

use crate::folder_views::folder_key;
use crate::settings::SettingsStore;

/// How many searches a folder keeps, all of them shown; the oldest is forgotten first.
pub(crate) const MAX_SEARCHES: usize = 5;
/// How many folders are remembered; the one searched longest ago is forgotten first.
const MAX_FOLDERS: usize = 1000;
/// A longer search (a pasted text) isn't remembered.
const MAX_CHARS: usize = 200;
/// A burst of changes becomes one write.
const SAVE_DELAY: Duration = Duration::from_millis(500);
/// Written into the file so a later format can tell old files apart.
const FILE_VERSION: u32 = 1;

/// Errors reading or writing the file. Logged, never shown, and without the searches themselves.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FolderSearchesError {
    /// The file exists but could not be read.
    #[error("could not read {}: {source}", .path.display())]
    Read {
        /// The file being read.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The file is not a folder searches file.
    #[error("{} is not a folder searches file: {source}", .path.display())]
    Parse {
        /// The file being read.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: serde_json::Error,
    },
    /// The searches could not be serialized.
    #[error("could not encode the folder searches: {0}")]
    Encode(#[source] serde_json::Error),
    /// The file could not be written.
    #[error("could not write {}: {source}", .path.display())]
    Write {
        /// The file being written.
        path: PathBuf,
        /// Underlying error.
        #[source]
        source: std::io::Error,
    },
}

/// The file: the folder searched last first, and its newest search first.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
struct StoredFile {
    version: u32,
    folders: Vec<StoredFolder>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct StoredFolder {
    path: PathBuf,
    /// Read one by one, so a bad one doesn't lose the rest.
    searches: Vec<serde_json::Value>,
}

struct Folder {
    key: String,
    /// The path as last searched, for the file.
    path: PathBuf,
    /// Newest first.
    searches: Vec<String>,
}

/// `text` as it is remembered; `None` for one that isn't.
fn remembered(text: &str) -> Option<&str> {
    let text = text.trim();
    (!text.is_empty() && text.chars().count() <= MAX_CHARS).then_some(text)
}

/// Searches ignore case, so two that differ only in it are one.
fn same_search(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

/// The searches themselves, without GPUI or files. The folder searched last comes first.
#[derive(Default)]
struct FolderSearches {
    folders: Vec<Folder>,
}

impl FolderSearches {
    fn get(&self, path: &Path) -> &[String] {
        let key = folder_key(path);
        self.folders
            .iter()
            .find(|f| f.key == key)
            .map_or(&[], |f| &f.searches)
    }

    /// Puts `text` first among the searches of `path`, in place of `replaces`. Returns whether it
    /// was not there before.
    fn record(&mut self, path: &Path, text: &str, replaces: Option<&str>) -> bool {
        let Some(text) = remembered(text) else {
            return false;
        };
        let key = folder_key(path);
        let mut searches = self
            .folders
            .iter()
            .position(|f| f.key == key)
            .map_or_default(|at| self.folders.remove(at).searches);
        if let Some(old) = replaces {
            searches.retain(|s| !same_search(s, old));
        }
        let before = searches.len();
        searches.retain(|s| !same_search(s, text));
        let new = searches.len() == before;
        searches.insert(0, text.to_owned());
        searches.truncate(MAX_SEARCHES);
        self.folders.insert(
            0,
            Folder {
                key,
                path: path.to_path_buf(),
                searches,
            },
        );
        self.folders.truncate(MAX_FOLDERS);
        new
    }

    /// Forgets one search of `path`. Returns whether it was there.
    fn remove(&mut self, path: &Path, text: &str) -> bool {
        let key = folder_key(path);
        let Some(at) = self.folders.iter().position(|f| f.key == key) else {
            return false;
        };
        let searches = &mut self.folders[at].searches;
        let before = searches.len();
        searches.retain(|s| !same_search(s, text));
        let removed = searches.len() != before;
        if searches.is_empty() {
            self.folders.remove(at);
        }
        removed
    }

    fn to_file(&self) -> StoredFile {
        StoredFile {
            version: FILE_VERSION,
            folders: self
                .folders
                .iter()
                .map(|f| StoredFolder {
                    path: f.path.clone(),
                    searches: f.searches.iter().map(|s| s.as_str().into()).collect(),
                })
                .collect(),
        }
    }

    /// Rebuilt from the file's list; the caps apply to a file edited by hand too.
    fn from_folders(folders: &[StoredFolder]) -> Self {
        let mut out = Self::default();
        for folder in folders.iter().rev() {
            for text in folder.searches.iter().rev().filter_map(|s| s.as_str()) {
                out.record(&folder.path, text, None);
            }
        }
        out
    }

    /// Lays `newer` (recorded before the file was read) over what was loaded.
    fn merge_newer(&mut self, newer: &Self) {
        for folder in newer.folders.iter().rev() {
            for text in folder.searches.iter().rev() {
                self.record(&folder.path, text, None);
            }
        }
    }
}

fn parse(bytes: &[u8], path: &Path) -> Result<FolderSearches, FolderSearchesError> {
    // Editors may add a byte order mark when saving UTF-8; serde_json rejects it.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let value: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|source| FolderSearchesError::Parse {
            path: path.to_path_buf(),
            source,
        })?;
    // One bad folder doesn't lose the rest.
    let folders: Vec<StoredFolder> = value
        .get("folders")
        .and_then(serde_json::Value::as_array)
        .map_or_default(|list| {
            list.iter()
                .filter_map(|v| serde_json::from_value(v.clone()).ok())
                .collect()
        });
    Ok(FolderSearches::from_folders(&folders))
}

/// Reads the file; a missing file is simply an empty memory (first run).
fn load(path: &Path) -> Result<FolderSearches, FolderSearchesError> {
    match std::fs::read(path) {
        Ok(bytes) => parse(&bytes, path),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(FolderSearches::default()),
        Err(source) => Err(FolderSearchesError::Read {
            path: path.to_path_buf(),
            source,
        }),
    }
}

/// Writes through a temporary file and a rename, so a crash halfway never leaves a broken file.
fn save(path: &Path, file: &StoredFile) -> Result<(), FolderSearchesError> {
    let write_err = |source| FolderSearchesError::Write {
        path: path.to_path_buf(),
        source,
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(write_err)?;
    }
    let json = serde_json::to_vec_pretty(file).map_err(FolderSearchesError::Encode)?;
    let tmp = path.with_extension("json.tmp");
    arke_core::fs::replace_file(path, &tmp, json).map_err(write_err)
}

/// `%APPDATA%\Arke\folder_searches.json`, next to the settings (string work only).
pub(crate) fn default_path() -> Option<PathBuf> {
    crate::paths::roaming_file("folder_searches.json")
}

/// A file to write, and whom to tell once it is written (quitting waits for that).
type Write = (StoredFile, Option<flume::Sender<()>>);

/// The app-wide memory. The search boxes record into it and show from it; it saves itself.
pub(crate) struct FolderSearchStore {
    searches: FolderSearches,
    /// The file has been read (always true without a file).
    loaded: bool,
    /// Cleared before the file arrived: what it holds is dropped.
    cleared: bool,
    path: Option<PathBuf>,
    /// The save thread; started on the first save.
    writer: Option<flume::Sender<Write>>,
    /// Changed since it was last handed to the writer.
    unsaved: bool,
    save_task: Option<Task<()>>,
    _quit: Option<Subscription>,
}

struct GlobalFolderSearches(Entity<FolderSearchStore>);

impl Global for GlobalFolderSearches {}

impl FolderSearchStore {
    /// Creates the app-wide memory and reads the file in the background. `path` is `None` to keep
    /// it in memory only (tests, benchmarks).
    pub(crate) fn init(path: Option<PathBuf>, cx: &mut App) -> Entity<Self> {
        let store = cx.new(|cx| Self {
            searches: FolderSearches::default(),
            loaded: path.is_none(),
            cleared: false,
            path: path.clone(),
            writer: None,
            unsaved: false,
            save_task: None,
            _quit: path
                .is_some()
                .then(|| cx.on_app_quit(Self::save_before_quit)),
        });
        cx.set_global(GlobalFolderSearches(store.clone()));
        let Some(path) = path else {
            return store;
        };
        let (tx, rx) = flume::bounded::<FolderSearches>(1);
        let spawned = std::thread::Builder::new()
            .name("folder-searches-load".into())
            .spawn(move || {
                let searches = load(&path).unwrap_or_else(|err| {
                    // The broken file stays for the user to look at; the next save replaces it.
                    log::warn!("{err}");
                    FolderSearches::default()
                });
                let _ = tx.send(searches);
            });
        if let Err(err) = spawned {
            log::warn!("could not start reading the folder searches: {err}");
            store.update(cx, |store, cx| {
                store.finish_loading(FolderSearches::default(), cx);
            });
            return store;
        }
        let weak = store.downgrade();
        cx.spawn(async move |cx| {
            let searches = rx.recv_async().await.unwrap_or_default();
            let _ = weak.update(cx, |store, cx| store.finish_loading(searches, cx));
        })
        .detach();
        store
    }

    /// The app-wide memory; created in memory only if nothing set it up (GPUI tests).
    pub(crate) fn global(cx: &mut App) -> Entity<Self> {
        match cx.try_global::<GlobalFolderSearches>() {
            Some(g) => g.0.clone(),
            None => Self::init(None, cx),
        }
    }

    /// Whether searches are remembered and shown at all (Settings › Search).
    fn used(cx: &App) -> bool {
        SettingsStore::try_global(cx).is_none_or(|s| s.read(cx).settings.remember_searches.0)
    }

    /// What to offer in `folder`, newest first; nothing while it is off in settings.
    pub(crate) fn offered<'a>(folder: &Path, cx: &'a App) -> &'a [String] {
        if !Self::used(cx) {
            return &[];
        }
        cx.try_global::<GlobalFolderSearches>()
            .map_or(&[], |g| g.0.read(cx).searches.get(folder))
    }

    /// Records a search used in `folder`, in place of `replaces`, unless it is off in settings.
    /// Returns whether the folder didn't have it yet.
    pub(crate) fn record(folder: &Path, text: &str, replaces: Option<&str>, cx: &mut App) -> bool {
        if !Self::used(cx) {
            return false;
        }
        Self::global(cx).update(cx, |store, cx| {
            let new = store.searches.record(folder, text, replaces);
            store.unsaved = true;
            store.save_soon(cx);
            cx.notify();
            new
        })
    }

    /// Forgets one search of `folder`: written at once, as any choice the user makes.
    pub(crate) fn remove(&mut self, folder: &Path, text: &str, cx: &mut Context<Self>) {
        if self.searches.remove(folder, text) {
            self.unsaved = true;
            self.send_to_writer(None);
            cx.notify();
        }
    }

    /// Forgets every search ("Clear history"): written at once too.
    pub(crate) fn clear(&mut self, cx: &mut Context<Self>) {
        self.searches = FolderSearches::default();
        self.cleared = !self.loaded;
        self.unsaved = true;
        self.send_to_writer(None);
        cx.notify();
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.searches.folders.is_empty()
    }

    /// The file arrived. What was recorded in the meantime is newer and goes first.
    fn finish_loading(&mut self, mut loaded: FolderSearches, cx: &mut Context<Self>) {
        if !self.cleared {
            loaded.merge_newer(&self.searches);
            self.searches = loaded;
        }
        self.loaded = true;
        if self.unsaved {
            self.save_soon(cx);
        }
        cx.notify();
    }

    fn save_soon(&mut self, cx: &mut Context<Self>) {
        if self.path.is_none() {
            return;
        }
        // A newer change replaces the save that hasn't happened yet.
        self.save_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_DELAY).await;
            let _ = this.update(cx, |store, _| {
                store.send_to_writer(None);
            });
        }));
    }

    /// Quitting: what changed is written before the process ends.
    fn save_before_quit(&mut self, _: &mut Context<Self>) -> impl Future<Output = ()> + use<> {
        let (tx, rx) = flume::bounded::<()>(1);
        let sent = self.send_to_writer(Some(tx));
        async move {
            if sent {
                let _ = rx.recv_async().await;
            }
        }
    }

    /// Gives the writer the searches if they changed since it last got them; `written` hears once
    /// they are in the file. Returns whether anything was sent.
    fn send_to_writer(&mut self, written: Option<flume::Sender<()>>) -> bool {
        let Some(path) = self.path.clone() else {
            return false;
        };
        // Not before the file was read, which would overwrite it with only this session's
        // searches, unless they were all cleared.
        if !self.unsaved || !(self.loaded || self.cleared) {
            return false;
        }
        let file = self.searches.to_file();
        let writer = self.writer.get_or_insert_with(|| {
            let (tx, rx) = flume::unbounded::<Write>();
            // One thread writes in order, so an older snapshot never lands after a newer one.
            crate::explorer::spawn_thread("folder-searches-save", move || {
                while let Ok((mut file, waiting)) = rx.recv() {
                    let mut waiting: Vec<flume::Sender<()>> = waiting.into_iter().collect();
                    // Only the newest snapshot matters.
                    while let Ok((newer, tx)) = rx.try_recv() {
                        file = newer;
                        waiting.extend(tx);
                    }
                    if let Err(err) = save(&path, &file) {
                        log::warn!("{err}");
                    }
                    for tx in waiting {
                        let _ = tx.send(());
                    }
                }
            });
            tx
        });
        if writer.send((file, written)).is_err() {
            // The thread couldn't start; tried again on the next save.
            self.writer = None;
            return false;
        }
        self.unsaved = false;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: &str = r"C:\work\a";
    const B: &str = r"C:\work\b";

    fn all(searches: &FolderSearches, folder: &str) -> Vec<String> {
        searches.get(Path::new(folder)).to_vec()
    }

    fn with(folder: &str, texts: &[&str]) -> FolderSearches {
        let mut searches = FolderSearches::default();
        for text in texts {
            searches.record(Path::new(folder), text, None);
        }
        searches
    }

    #[test]
    fn each_folder_has_its_own_searches_newest_first() {
        let mut s = with(A, &["one", "two"]);
        s.record(Path::new(B), "three", None);
        assert_eq!(all(&s, A), ["two", "one"]);
        assert_eq!(all(&s, B), ["three"]);
        for other in [r"C:\work", r"C:\work\a\below"] {
            assert!(all(&s, other).is_empty(), "{other}");
        }
    }

    #[test]
    #[cfg_attr(not(windows), ignore = "Windows folder names ignore case")]
    fn a_folder_is_found_however_it_is_written() {
        let s = with(A, &["one"]);
        assert_eq!(all(&s, r"c:\WORK\A\"), ["one"]);
    }

    #[test]
    fn a_search_used_again_moves_to_the_front_as_typed_last() {
        let mut s = with(A, &["Report", "two"]);
        assert!(!s.record(Path::new(A), "  report ", None));
        assert_eq!(all(&s, A), ["report", "two"]);
        assert!(s.record(Path::new(A), "three", None));
    }

    #[test]
    fn a_search_typed_on_replaces_the_one_before() {
        let mut s = with(A, &["old", "rep"]);
        assert!(s.record(Path::new(A), "report", Some("rep")));
        assert_eq!(all(&s, A), ["report", "old"]);
    }

    #[test]
    fn the_oldest_goes_past_the_caps() {
        let s = with(A, &["1", "2", "3", "4", "5", "6"]);
        assert_eq!(all(&s, A), ["6", "5", "4", "3", "2"]);

        let mut s = FolderSearches::default();
        for n in 0..=MAX_FOLDERS {
            s.record(Path::new(&format!(r"C:\{n}")), "x", None);
        }
        assert_eq!(s.folders.len(), MAX_FOLDERS);
        assert!(all(&s, r"C:\0").is_empty());
        assert_eq!(all(&s, r"C:\1"), ["x"]);
    }

    #[test]
    fn blank_and_very_long_searches_are_left_out() {
        let long = "あ".repeat(MAX_CHARS);
        let s = with(A, &["  ", &format!("{long}x"), &long]);
        assert_eq!(all(&s, A), [long]);
    }

    #[test]
    fn one_search_can_be_forgotten() {
        let mut s = with(A, &["one", "two"]);
        assert!(s.remove(Path::new(A), "one"));
        assert!(!s.remove(Path::new(A), "one"));
        assert_eq!(all(&s, A), ["two"]);
        s.remove(Path::new(A), "two");
        assert!(s.folders.is_empty(), "nothing is kept of the folder");
    }

    #[test]
    fn the_file_round_trips() {
        let mut s = with(A, &["one", "type:image 報告"]);
        s.record(Path::new(B), "three", None);
        let json = serde_json::to_vec(&s.to_file()).unwrap();
        let back = parse(&json, Path::new("s.json")).unwrap();
        assert_eq!(back.to_file(), s.to_file());
    }

    #[test]
    fn what_cant_be_read_is_skipped_one_by_one() {
        let mixed = br#"{"version":1,"folders":[{"path":"C:\\work\\a","searches":["one",7,"two"]},
            {"path":7,"searches":["x"]},{"searches":[]}]}"#;
        let s = parse(mixed, Path::new("s.json")).unwrap();
        assert_eq!(all(&s, A), ["one", "two"]);
        assert_eq!(s.folders.len(), 1);
        assert!(parse(b"not json", Path::new("s.json")).is_err());
        assert!(
            parse(b"{}", Path::new("s.json"))
                .unwrap()
                .folders
                .is_empty()
        );
    }

    #[test]
    fn searches_made_while_loading_go_first() {
        let mut loaded = with(A, &["old", "both"]);
        loaded.merge_newer(&with(A, &["new", "both"]));
        assert_eq!(all(&loaded, A), ["both", "new", "old"]);
    }

    #[test]
    fn a_missing_file_is_empty_and_a_saved_one_comes_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deeper").join("s.json");
        assert!(load(&path).unwrap().folders.is_empty());
        save(&path, &with(A, &["one"]).to_file()).unwrap();
        assert_eq!(all(&load(&path).unwrap(), A), ["one"]);
    }
}
