// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests: the searches remembered per folder and offered by the search panel (fork).

use super::search::{in_search_box, panel_name, panel_read, panel_shown, search_tokens};
use super::*;
use crate::explorer::scope::{PanelItem, Scope};
use crate::folder_searches::FolderSearchStore;
use crate::settings::OnByDefault;
use arke_core::index_query::Facet;

const A: &str = r"C:\r\a";
const B: &str = r"C:\r\b";

fn offered(cx: &mut VisualTestContext, folder: &str) -> Vec<String> {
    cx.update(|_, cx| FolderSearchStore::offered(Path::new(folder), cx).to_vec())
}

fn remember(cx: &mut VisualTestContext, folder: &str, texts: &[&str]) {
    cx.update(|_, cx| {
        for text in texts {
            FolderSearchStore::record(Path::new(folder), text, None, cx);
        }
    });
}

fn setup_folders(cx: &mut TestAppContext) -> (Entity<Explorer>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\r", vec![dir("a"), dir("b")]);
    fs.insert_dir(
        A,
        vec![dir("reports"), file("report.txt", 1), file("photo.jpg", 1)],
    );
    fs.insert_dir(r"C:\r\a\reports", vec![file("deep.txt", 1)]);
    fs.insert_dir(B, vec![file("report.txt", 1)]);
    let (view, cx) = setup(cx, fs, Arc::default(), A);
    wait_until(cx, &view, "load", loaded(A));
    (view, cx)
}

/// Types `text` in the box and waits for the list to show `count` items.
fn search(view: &Entity<Explorer>, cx: &mut VisualTestContext, text: &str, count: usize) {
    cx.dispatch_action(FocusFilter);
    cx.simulate_input(text);
    wait_until(cx, view, "filtered", move |v| view_names(v).len() == count);
}

fn go(view: &Entity<Explorer>, cx: &mut VisualTestContext, path: &'static str) {
    view.update(cx, |v, cx| {
        v.navigate(PathBuf::from(path), NavKind::New, cx);
    });
    wait_until(cx, view, "navigate", loaded(path));
}

/// Enter on a result remembers the search for the folder searched, not the one opened, its
/// parent or another.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn opening_a_result_remembers_the_search_for_its_folder(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    search(&view, cx, "reports", 1);
    assert!(offered(cx, A).is_empty(), "typing alone records nothing");
    cx.simulate_keystrokes("enter");
    wait_until(cx, &view, "opened", loaded(r"C:\r\a\reports"));
    assert_eq!(offered(cx, A), ["reports"]);
    for other in [r"C:\r\a\reports", r"C:\r", B] {
        assert!(offered(cx, other).is_empty(), "{other}");
    }
}

/// What is dropped, finds nothing or is still blank isn't remembered.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn abandoned_searches_are_not_remembered(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    search(&view, cx, "report", 2);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(offered(cx, A).is_empty(), "Esc");

    search(&view, cx, "nothing-like-it", 0);
    view.update(cx, Explorer::note_search);
    assert!(offered(cx, A).is_empty(), "no result");

    go(&view, cx, B);
    assert!(offered(cx, A).is_empty(), "another folder opened over it");
    view.update(cx, Explorer::note_search);
    assert!(offered(cx, B).is_empty(), "nothing in the box");
}

/// Typed on after the list was used, the longer search takes the shorter one's place; a search
/// that was there before stays.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn a_search_typed_on_takes_the_place_of_the_shorter(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    let note = |cx: &mut VisualTestContext| view.update(cx, Explorer::note_search);
    search(&view, cx, "rep", 2);
    note(cx);
    note(cx);
    assert_eq!(offered(cx, A), ["rep"]);
    cx.simulate_input("orts");
    wait_until(cx, &view, "narrower", |v| view_names(v).len() == 1);
    note(cx);
    assert_eq!(offered(cx, A), ["reports"]);

    // Emptied: another search, even with the same start.
    cx.simulate_keystrokes("ctrl-a delete");
    search(&view, cx, "rep", 2);
    note(cx);
    assert_eq!(offered(cx, A), ["rep", "reports"]);
    cx.simulate_keystrokes("escape");

    // "rep" is an earlier search now: typing on from it keeps it.
    search(&view, cx, "rep", 2);
    note(cx);
    cx.simulate_input("ort.");
    wait_until(cx, &view, "one file", |v| view_names(v).len() == 1);
    note(cx);
    assert_eq!(offered(cx, A), ["report.", "rep", "reports"]);
}

/// Subfolder searches belong to the folder they search; whole-PC ones to none.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn the_scope_decides_the_folder(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.search_in_folder(PathBuf::from(r"C:\r\a\reports"), window, cx);
        });
    });
    cx.simulate_input("deep");
    wait_until(cx, &view, "found below", |v| {
        v.search.results.as_ref().is_some_and(|r| r.hits.len() == 1)
    });
    view.update(cx, Explorer::note_search);
    assert_eq!(offered(cx, r"C:\r\a\reports"), ["deep"]);
    assert!(offered(cx, A).is_empty());

    remember(cx, A, &["report"]);
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(FocusFilter);
    view.update(cx, |v, cx| v.set_scope(Scope::Computer, cx));
    cx.run_until_parked();
    let rows = view.update(cx, |v, cx| v.panel_rows(cx));
    assert!(
        !rows
            .iter()
            .flatten()
            .any(|i| matches!(i, PanelItem::Recent(_))),
        "not offered for the whole PC"
    );
}

/// The panel's keys: down from the scopes onto the searches, Delete forgets one and stays by it,
/// Enter puts one back in the box with its conditions as tokens and searches.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn recent_searches_work_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    remember(cx, A, &["old", "type:image photo", "report"]);
    cx.dispatch_action(FocusFilter);
    cx.run_until_parked();
    let on = |cx: &mut VisualTestContext| panel_read(cx).1;
    cx.simulate_keystrokes("alt-down down");
    assert_eq!(on(cx).as_deref(), Some("report"));
    cx.simulate_keystrokes("down down");
    assert_eq!(on(cx).as_deref(), Some("old"));
    cx.simulate_keystrokes("delete");
    assert_eq!(on(cx).as_deref(), Some("type:image photo"), "the one left");
    assert_eq!(offered(cx, A), ["report", "type:image photo"]);

    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(search_tokens(cx), ["Images"]);
    assert_eq!(view.update(cx, |v, _| v.query.clone()), "type:image photo");
    assert!(in_search_box(cx) && !panel_shown(cx));
    wait_until(cx, &view, "searched", |v| view_names(v) == ["photo.jpg"]);

    // With none left the panel is as it was: from the scopes straight to the filters.
    cx.simulate_keystrokes("escape");
    cx.dispatch_action(FocusFilter);
    cx.simulate_keystrokes("alt-down down delete delete");
    assert!(offered(cx, A).is_empty());
    assert_eq!(on(cx), Some(panel_name(PanelItem::Scope(Scope::Here))));
    cx.simulate_keystrokes("down");
    assert_eq!(on(cx), Some(panel_name(PanelItem::Filter(Facet::Type))));
}

/// A low window shows fewer, so the panel stays below the box; they are all kept.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn a_low_window_offers_as_many_as_fit(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    remember(cx, A, &["1", "2", "3", "4", "5"]);
    cx.dispatch_action(FocusFilter);
    let rows = |cx: &mut VisualTestContext, height: f32| {
        cx.simulate_resize(gpui::size(gpui::px(760.), gpui::px(height)));
        cx.run_until_parked();
        let rows = view.update(cx, |v, cx| v.panel_rows(cx));
        rows.iter()
            .flatten()
            .filter(|i| matches!(i, PanelItem::Recent(_)))
            .count()
    };
    assert_eq!(rows(cx, 800.), 5);
    assert_eq!(rows(cx, 480.), 1, "the lowest window");
    assert_eq!(rows(cx, 800.), 5);
    assert_eq!(offered(cx, A).len(), 5);
}

/// Off in Settings › Search: nothing is recorded or offered, and what was there comes back.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn turned_off_nothing_is_recorded_or_offered(cx: &mut TestAppContext) {
    let (view, cx) = setup_folders(cx);
    let set = |cx: &mut VisualTestContext, on: bool| {
        cx.update(|_, cx| {
            crate::settings::SettingsStore::global(cx).update(cx, |s, cx| {
                s.update(|st| st.remember_searches = OnByDefault(on), cx);
            });
        });
    };
    remember(cx, A, &["report"]);
    set(cx, false);
    assert!(offered(cx, A).is_empty());
    search(&view, cx, "photo", 1);
    view.update(cx, Explorer::note_search);
    set(cx, true);
    assert_eq!(offered(cx, A), ["report"]);
}

/// "Clear history" forgets every folder's searches, not the items opened, which have their own.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn clearing_forgets_every_folder_but_not_the_items_opened(cx: &mut TestAppContext) {
    use crate::search_history::SearchHistory;
    let (_view, cx) = setup_folders(cx);
    remember(cx, A, &["one"]);
    remember(cx, B, &["two"]);
    cx.update(|_, cx| {
        SearchHistory::record(Path::new(r"C:\r\a\photo.jpg"), false, cx);
        FolderSearchStore::global(cx).update(cx, FolderSearchStore::clear);
    });
    assert!(offered(cx, A).is_empty() && offered(cx, B).is_empty());
    cx.update(|_, cx| {
        assert!(FolderSearchStore::global(cx).read(cx).is_empty());
        assert_eq!(SearchHistory::global(cx).read(cx).len(), 1);
    });
}
