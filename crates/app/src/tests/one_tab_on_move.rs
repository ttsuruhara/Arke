// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for the fork's setting that keeps one tab per folder also when moving within a tab
//! (`docs/fork/one-tab-on-move.md`): off, a move goes on in the tab as before; on, the tab already
//! on the folder comes forward and the one left keeps its folder.

use super::kit::{change, draw_until as settle, refresh};
use super::sidebar_tree::{fs, row, window_at};
use super::*;
use crate::explorer::{FocusPathBar, GoBack, GoUp};

const ROOT: &str = r"C:\";
const WORK: &str = r"C:\work";
const REPORTS: &str = r"C:\work\reports";
const MUSIC: &str = r"C:\music";

/// A window with a tab on each of `folders`, the first in front, the setting `on` or off.
fn window<'a>(
    cx: &'a mut TestAppContext,
    on: bool,
    folders: &[&str],
) -> (Entity<Workspace>, &'a mut VisualTestContext) {
    let (ws, cx) = window_at(cx, fs(), folders[0]);
    wait_front(&ws, cx, folders[0]);
    change(cx, move |s| s.one_tab_on_move = on);
    for folder in &folders[1..] {
        ws.update_in(cx, |ws, window, cx| {
            let at = ws.tab_views().count();
            ws.open_tab(PathBuf::from(folder), at, true, window, cx);
        });
        wait_front(&ws, cx, folder);
    }
    ws.update_in(cx, |ws, window, cx| ws.activate(0, window, cx));
    refresh(cx);
    (ws, cx)
}

/// Draws frames until the tab in front shows `path`.
fn wait_front(ws: &Entity<Workspace>, cx: &mut VisualTestContext, path: &str) {
    let view = front(ws, cx);
    wait_until(cx, &view, path, loaded(path));
    refresh(cx);
}

fn front(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Entity<Explorer> {
    ws.update(cx, |ws, _| ws.active_view().clone())
}

/// The folders of the tabs, and which tab is in front.
#[track_caller]
fn assert_tabs(ws: &Entity<Workspace>, cx: &mut VisualTestContext, folders: &[&str], at: usize) {
    let now = ws.update(cx, |ws, cx| {
        let paths: Vec<PathBuf> = tab_paths(ws, cx).into_iter().flatten().collect();
        (paths, ws.active)
    });
    let expected: Vec<PathBuf> = folders.iter().map(PathBuf::from).collect();
    assert_eq!(now, (expected, at));
}

/// Opens the item `name` of the folder in front with Enter.
fn enter(ws: &Entity<Workspace>, cx: &mut VisualTestContext, folder: &str, name: &str) {
    let view = front(ws, cx);
    view.update(cx, |v, cx| {
        v.select_in_folder(Path::new(folder), vec![Arc::from(name)], cx);
    });
    refresh(cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
}

fn go_up(ws: &Entity<Workspace>, cx: &mut VisualTestContext) {
    let view = front(ws, cx);
    view.update_in(cx, |v, window, cx| v.go_up(&GoUp, window, cx));
    cx.run_until_parked();
}

fn click(cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>) {
    cx.simulate_click(at, gpui::Modifiers::none());
    cx.run_until_parked();
}

/// Off (the default): a folder opened from the list opens in this tab, another tab on it or not.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn off_a_folder_opens_in_this_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, false, &[WORK, REPORTS]);
    enter(&ws, cx, WORK, "reports");
    wait_front(&ws, cx, REPORTS);
    assert_tabs(&ws, cx, &[REPORTS, REPORTS], 0);
}

/// On: the tab already on the folder comes forward; the one it was opened from keeps its folder
/// and its selection.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_the_tab_on_the_folder_comes_forward(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK, REPORTS]);
    let left = front(&ws, cx);
    enter(&ws, cx, WORK, "reports");
    assert_tabs(&ws, cx, &[WORK, REPORTS], 1);
    let names = left.update(cx, |v, _| selected_names(v));
    assert_eq!(names, ["reports"]);
}

/// On, with no other tab on the folder: this tab goes there, as without the setting.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_folder_no_tab_shows_opens_here(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK, MUSIC]);
    enter(&ws, cx, WORK, "reports");
    wait_front(&ws, cx, REPORTS);
    assert_tabs(&ws, cx, &[REPORTS, MUSIC], 0);
}

/// On: Up goes to the tab on the parent, with the folder left selected there.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_up_goes_to_the_tab_on_the_parent(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[REPORTS, WORK]);
    go_up(&ws, cx);
    assert_tabs(&ws, cx, &[REPORTS, WORK], 1);
    let names = front(&ws, cx).update(cx, |v, _| selected_names(v));
    assert_eq!(names, ["reports"]);
}

/// On: the path bar, a folder of it clicked or a path typed, goes to the tab on the folder.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_the_path_bar_goes_to_the_tab_on_the_folder(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[REPORTS, ROOT, MUSIC]);
    let crumb = cx.debug_bounds("crumb-0").expect("the drive").center();
    click(cx, crumb);
    assert_tabs(&ws, cx, &[REPORTS, ROOT, MUSIC], 1);

    ws.update_in(cx, |ws, window, cx| ws.activate(0, window, cx));
    refresh(cx);
    cx.dispatch_action(FocusPathBar);
    cx.run_until_parked();
    cx.simulate_input(MUSIC);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_tabs(&ws, cx, &[REPORTS, ROOT, MUSIC], 2);
    ws.update_in(cx, |ws, window, cx| ws.activate(0, window, cx));
    refresh(cx);
    assert!(!path_bar::editing_path(cx), "the box closed");
}

/// On: a click in the sidebar that would move this tab goes to the tab on the folder, and Home
/// over the tab gives way.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_sidebar_click_goes_to_the_tab_on_the_folder(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK, MUSIC]);
    settle(cx, "the tree shows music", |cx| {
        cx.debug_bounds("sidebar music").is_some()
    });
    let at = row(cx, "music");
    click(cx, at);
    assert_tabs(&ws, cx, &[WORK, MUSIC], 1);

    ws.update_in(cx, |ws, window, cx| ws.activate(0, window, cx));
    open_home(cx, false);
    cx.run_until_parked();
    assert_eq!(shown_page(cx), Some(t!("home.title").into_owned()));
    let at = row(cx, "music");
    click(cx, at);
    assert_tabs(&ws, cx, &[WORK, MUSIC], 1);
    ws.update_in(cx, |ws, window, cx| ws.activate(0, window, cx));
    refresh(cx);
    assert_eq!(shown_page(cx), None, "Home gave way");
}

/// On: Back stays in the tab whose history it is, another tab on the folder or not.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_back_stays_in_the_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK]);
    enter(&ws, cx, WORK, "reports");
    wait_front(&ws, cx, REPORTS);
    ws.update_in(cx, |ws, window, cx| {
        ws.open_tab(PathBuf::from(WORK), 1, false, window, cx);
    });
    let behind = ws.update(cx, |ws, _| ws.tab_views().nth(1).unwrap().clone());
    wait_until(cx, &behind, WORK, loaded(WORK));
    front(&ws, cx).update_in(cx, |v, window, cx| v.go_back(&GoBack, window, cx));
    wait_front(&ws, cx, WORK);
    assert_tabs(&ws, cx, &[WORK, WORK], 0);
}

/// On: Left and Right in the column view browse the columns, so they stay in the tab.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_the_arrow_keys_of_the_column_view_stay_in_the_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK, REPORTS, ROOT]);
    cx.dispatch_action(crate::explorer::ViewColumns);
    cx.run_until_parked();
    front(&ws, cx).update(cx, |v, cx| {
        v.select_in_folder(Path::new(WORK), vec![Arc::from("reports")], cx);
    });
    refresh(cx);
    cx.simulate_keystrokes("right");
    wait_front(&ws, cx, REPORTS);
    assert_tabs(&ws, cx, &[REPORTS, REPORTS, ROOT], 0);
    cx.simulate_keystrokes("left");
    wait_front(&ws, cx, WORK);
    cx.simulate_keystrokes("left");
    wait_front(&ws, cx, ROOT);
    assert_tabs(&ws, cx, &[ROOT, REPORTS, ROOT], 0);
}

/// On: a move with an item to select (a search result's location) selects it in the other tab.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_place_to_select_in_is_selected_in_the_other_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[MUSIC, WORK]);
    front(&ws, cx).update(cx, |v, cx| {
        v.move_to(PathBuf::from(WORK), vec![Arc::from("a.txt")], cx);
    });
    cx.run_until_parked();
    assert_tabs(&ws, cx, &[MUSIC, WORK], 1);
    let names = front(&ws, cx).update(cx, |v, _| selected_names(v));
    assert_eq!(names, ["a.txt"]);
}

/// On: a pane left behind that is told to move later (a slow answer) moves by itself: the tab in
/// use stays in front.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_late_move_behind_leaves_the_front_alone(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[MUSIC, WORK, REPORTS]);
    let behind = ws.update(cx, |ws, _| ws.tab_views().nth(2).unwrap().clone());
    behind.update(cx, |v, cx| v.move_to(PathBuf::from(WORK), Vec::new(), cx));
    wait_until(cx, &behind, WORK, loaded(WORK));
    assert_tabs(&ws, cx, &[MUSIC, WORK, WORK], 0);
}

/// It adds to "One tab per folder": with that off, it does nothing.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn it_needs_one_tab_per_folder(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[WORK, REPORTS]);
    change(cx, |s| s.one_tab_per_folder = false);
    enter(&ws, cx, WORK, "reports");
    wait_front(&ws, cx, REPORTS);
    assert_tabs(&ws, cx, &[REPORTS, REPORTS], 0);
}

/// On: the other side of the same split is no other tab, and a split browsed in step stays in
/// step rather than going to another tab.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_split_goes_on_in_its_own_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true, &[REPORTS]);
    let (left, right) = super::tabs::split_to(&ws, cx, WORK);
    left.update_in(cx, |v, window, cx| v.go_up(&GoUp, window, cx));
    wait_until(cx, &left, "both sides on it", loaded(WORK));
    assert!(right.update(cx, |v, _| loaded(WORK)(v)));

    // In step, with a tab on the parent: Up moves both sides.
    ws.update_in(cx, |ws, window, cx| {
        ws.open_tab(PathBuf::from(ROOT), 1, false, window, cx);
    });
    let behind = ws.update(cx, |ws, _| ws.tab_views().nth(1).unwrap().clone());
    wait_until(cx, &behind, ROOT, loaded(ROOT));
    left.update(cx, |_, cx| cx.emit(ExplorerEvent::ToggleSync));
    cx.run_until_parked();
    go_up(&ws, cx);
    wait_until(cx, &left, "the left side up", loaded(ROOT));
    wait_until(cx, &right, "the right side up", loaded(ROOT));
    assert_eq!(ws.update(cx, |ws, _| ws.active), 0);
}
