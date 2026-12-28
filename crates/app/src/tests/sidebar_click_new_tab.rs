// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for the fork's setting that opens a sidebar folder in a new tab on a plain click
//! (`docs/fork/sidebar-click-new-tab.md`): off, a click opens the folder in the active tab and
//! Ctrl+click in a new one, as before; on, the two swap, except that a tab already on the folder
//! or showing Home takes the folder itself.

use gpui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent};

use super::kit::{change, draw_until as settle, refresh};
use super::sidebar_tree::{expanded, fs, row, window_at};
use super::*;
use crate::settings::SettingsStore;

/// Clicks the sidebar row labelled `label` with `modifiers` held, as the `click_count`th click of
/// a run.
fn click_row(cx: &mut VisualTestContext, label: &str, modifiers: Modifiers, click_count: usize) {
    let at = row(cx, label);
    click_at(cx, at, modifiers, click_count);
}

/// Clicks at `at`, as the `click_count`th click of a run.
fn click_at(
    cx: &mut VisualTestContext,
    at: gpui::Point<gpui::Pixels>,
    modifiers: Modifiers,
    click_count: usize,
) {
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count,
        first_mouse: false,
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: at,
        modifiers,
        click_count,
    });
    cx.run_until_parked();
}

fn ctrl() -> Modifiers {
    Modifiers {
        control: true,
        ..Modifiers::default()
    }
}

/// A window on `C:\work` with the tree open to it, the setting `on` or off.
fn window(cx: &mut TestAppContext, on: bool) -> (Entity<Workspace>, &mut VisualTestContext) {
    let (ws, cx) = window_at(cx, fs(), r"C:\work");
    change(cx, move |s| s.sidebar_click_new_tab = on);
    settle(cx, "the tree shows music", |cx| {
        cx.debug_bounds("sidebar music").is_some()
    });
    (ws, cx)
}

/// The folders of the tabs, and which tab is in front.
fn tabs(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> (Vec<PathBuf>, usize) {
    ws.update(cx, |ws, cx| {
        let paths = tab_paths(ws, cx).into_iter().flatten().collect();
        (paths, ws.active)
    })
}

/// Draws frames until the tab in front shows `path`.
fn wait_front(ws: &Entity<Workspace>, cx: &mut VisualTestContext, path: &str) {
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, path, loaded(path));
    refresh(cx);
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

/// Off (the default): a click opens the folder in the active tab, Ctrl+click in a new tab behind
/// it, as before the setting.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn off_a_click_opens_the_folder_in_this_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, false);
    assert!(
        !cx.update(|_, cx| SettingsStore::global(cx)
            .read(cx)
            .settings
            .sidebar_click_new_tab),
        "off by default"
    );
    click_row(cx, "music", Modifiers::none(), 1);
    wait_front(&ws, cx, r"C:\music");
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\music"]), 0));

    click_row(cx, "work", ctrl(), 1);
    assert_eq!(
        tabs(&ws, cx),
        (paths(&[r"C:\music", r"C:\work"]), 0),
        "Ctrl+click: a new tab behind"
    );
}

/// On: a click opens the folder in a new tab at the end, in front; the tab it was on stays.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_click_opens_a_new_tab_in_front(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true);
    click_row(cx, "music", Modifiers::none(), 1);
    wait_front(&ws, cx, r"C:\music");
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\work", r"C:\music"]), 1));
}

/// On: Ctrl+click opens the folder in the active tab, as a plain click does with it off.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_ctrl_click_opens_the_folder_in_this_tab(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true);
    click_row(cx, "music", ctrl(), 1);
    wait_front(&ws, cx, r"C:\music");
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\music"]), 0));
}

/// On: a click on the folder the active tab shows, or with Home over the active tab, opens it in
/// that tab: no second tab on the same folder, no Home tab left behind.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_the_tab_on_the_folder_or_on_home_takes_it(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true);
    click_row(cx, "work", Modifiers::none(), 1);
    assert_eq!(
        tabs(&ws, cx),
        (paths(&[r"C:\work"]), 0),
        "the folder it shows"
    );

    open_home(cx, false);
    click_row(cx, "music", Modifiers::none(), 1);
    wait_front(&ws, cx, r"C:\music");
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\music"]), 0), "Home");
}

/// On, with one tab per folder (on by default): a click on a folder another tab shows brings
/// that tab forward instead of opening one more.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_folder_with_a_tab_brings_that_tab_forward(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, true);
    click_row(cx, "music", Modifiers::none(), 1);
    wait_front(&ws, cx, r"C:\music");
    assert_eq!(tabs(&ws, cx).1, 1);

    // The first tab is still on `work`.
    click_row(cx, "work", Modifiers::none(), 1);
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\work", r"C:\music"]), 0));
}

/// On: a double-click opens one new tab (on the first click) and expands the row (on the second),
/// as it expands the row with the setting off.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn on_a_double_click_opens_one_tab_and_expands_the_row(cx: &mut TestAppContext) {
    let (ws, cx) = window_at(cx, fs(), r"C:\music");
    // The tabs above This PC, as the user has them: a new tab pushes the tree down.
    change(cx, |s| {
        s.sidebar_click_new_tab = true;
        s.sidebar_order = ["home", "favorites", "tabs", "this_pc", "network"]
            .map(str::to_owned)
            .to_vec();
    });
    settle(cx, "the tree shows work", |cx| {
        cx.debug_bounds("sidebar work").is_some()
    });
    assert!(!expanded(&ws, cx, r"C:\work"));
    // Both clicks where the row was: the new tab's row in the sidebar may push the tree down
    // before the second click, which still expands the row the first one opened.
    let at = row(cx, "work");
    click_at(cx, at, Modifiers::none(), 1);
    assert_ne!(row(cx, "work"), at, "the row moved down");
    click_at(cx, at, Modifiers::none(), 2);
    wait_front(&ws, cx, r"C:\work");
    assert_eq!(tabs(&ws, cx), (paths(&[r"C:\music", r"C:\work"]), 1));
    settle(cx, "work expands", |cx| expanded(&ws, cx, r"C:\work"));
}

/// The menu of a folder's row tells how else "Open in new tab" is done: Ctrl+click with the
/// setting off, a plain click with it on.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn the_menu_tells_the_click_that_opens_a_new_tab(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, false);
    let open_row = |cx: &mut VisualTestContext| {
        side_menus::right_click(cx, "sidebar music");
        let rows = side_menus::drawn(cx).expect("a menu opens");
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        let label = t!("sidebar.open_in_new_tab").into_owned();
        rows.into_iter()
            .find(|r| r.starts_with(&label))
            .unwrap_or_else(|| panic!("no {label:?} row"))
    };
    let shown = |key: &str| format!("{} [{}]", t!("sidebar.open_in_new_tab"), t!(key));
    assert_eq!(open_row(cx), shown("menu.ctrl_click"));

    change(cx, |s| s.sidebar_click_new_tab = true);
    refresh(cx);
    assert_eq!(open_row(cx), shown("menu.click"));
}
