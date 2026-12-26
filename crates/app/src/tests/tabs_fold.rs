// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Fork (`docs/fork/tabs-fold.md`): the Tabs heading folds the vertical tabs to it and opens them
//! again, as the other sections' headings do; folded, the other sections take the tabs' room.

use gpui::{Bounds, Modifiers, Pixels, px, size};

use super::sidebar_tree::{change, refresh};
use super::tabs::save_workspace;
use super::*;
use crate::settings::{Settings, SettingsStore};

const LIST: &str = "sidebar-tabs-frame";
const PLACES: &str = "sidebar-places-frame";

fn folder(ix: usize) -> PathBuf {
    PathBuf::from(format!(r"C:\t{ix}"))
}

fn current(cx: &mut VisualTestContext) -> Settings {
    cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.clone())
}

fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> bool {
    cx.debug_bounds(selector).is_some()
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is drawn"))
}

fn height(cx: &mut VisualTestContext, selector: &'static str) -> Pixels {
    bounds(cx, selector).size.height
}

fn near(a: Pixels, b: Pixels) -> bool {
    (a - b).abs() <= px(1.)
}

fn click(cx: &mut VisualTestContext, selector: &'static str) {
    let at = bounds(cx, selector).center();
    cx.simulate_click(at, Modifiers::none());
    refresh(cx);
}

fn open_tab(ws: &Entity<Workspace>, cx: &mut VisualTestContext, ix: usize) {
    ws.update_in(cx, |ws, window, cx| {
        let at = ws.tab_views().count();
        ws.open_tab(folder(ix), at, true, window, cx);
    });
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    let path = folder(ix).to_string_lossy().into_owned();
    wait_until(cx, &view, &path, loaded(&path));
    refresh(cx);
}

/// A window `tall` pixels high with `tabs` tabs in the sidebar, the last in front, and
/// `favorites` favorites in a list over them, with eight drives.
fn window(
    cx: &mut TestAppContext,
    tabs: usize,
    favorites: usize,
    tall: f32,
) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    for ix in 0..30 {
        fs.insert_many(folder(ix), 1);
    }
    let shell = Arc::new(FakeShell::default());
    shell
        .extra_places
        .lock()
        .extend((b'D'..=b'K').map(|letter| crate::shell::Place {
            label: format!("Disk ({}:)", letter as char),
            path: PathBuf::from(format!(r"{}:\", letter as char)),
            kind: crate::shell::PlaceKind::Drive {
                remote: false,
                space: None,
            },
        }));
    let (ws, cx) = setup_workspace_with(cx, fs, shell, r"C:\t0");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t0"));
    for ix in 1..tabs {
        open_tab(&ws, cx, ix);
    }
    change(cx, move |st| {
        st.favorites = Some(Vec::new());
        st.pinned = (0..favorites).map(folder).collect();
    });
    cx.simulate_resize(size(px(1200.), px(tall)));
    refresh(cx);
    (ws, cx)
}

/// A click on the heading leaves it with how many tabs there are, remembered, and the next one
/// opens them again. The buttons in the heading don't fold them.
#[gpui::test]
fn a_click_on_the_tabs_heading_folds_them_and_opens_them(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, 3, 0, 900.);
    assert!(drawn(cx, LIST) && drawn(cx, "tab-0"));
    assert!(!drawn(cx, "tabs-count"));

    click(cx, "tabs-header");
    assert!(current(cx).tabs_folded, "kept in the settings");
    assert!(!drawn(cx, LIST) && !drawn(cx, "tab-0") && !drawn(cx, "tab-stack"));
    assert!(drawn(cx, "tabs-header") && drawn(cx, "tabs-count"));
    assert!(drawn(cx, "tabs-chevron"), "says it is folded");

    click(cx, "new-tab");
    cx.simulate_keystrokes("escape");
    refresh(cx);
    assert!(current(cx).tabs_folded, "New tab is a button of its own");

    click(cx, "tabs-header");
    assert!(!current(cx).tabs_folded);
    assert!(drawn(cx, LIST) && drawn(cx, "tab-0") && !drawn(cx, "tabs-count"));

    // To the top and back: the tabs are as they were left.
    click(cx, "tabs-header");
    click(cx, "toggle-tab-layout");
    assert!(drawn(cx, "tab-0"), "on top they don't fold");
    assert!(current(cx).tabs_folded);
}

/// The keyboard and screen readers fold them as they fold the other sections: Enter, or Left and
/// Right.
#[gpui::test]
fn the_keyboard_folds_the_tabs(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, 3, 0, 900.);
    cx.simulate_keystrokes("f6");
    refresh(cx);
    let cursor =
        |cx: &mut VisualTestContext| ws.update(cx, |ws, cx| ws.sidebar().read(cx).cursor());
    cx.simulate_keystrokes("home");
    refresh(cx);
    for _ in 0..30 {
        if cursor(cx).as_deref() == Some("section-tabs-header") {
            break;
        }
        cx.simulate_keystrokes("down");
        refresh(cx);
    }
    assert_eq!(cursor(cx).as_deref(), Some("section-tabs-header"));
    for (key, folded) in [
        ("left", true),
        ("left", true),
        ("right", false),
        ("right", false),
        ("enter", true),
        ("enter", false),
    ] {
        cx.simulate_keystrokes(key);
        refresh(cx);
        assert_eq!(current(cx).tabs_folded, folded, "after {key}");
    }
}

/// Folded, the places over the tabs take their room, past the height the line was dragged to
/// (which stays as saved); opened, everything is as tall as before, with the tab in front in view.
#[gpui::test]
fn the_places_take_the_room_of_the_folded_tabs(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx, 12, 25, 700.);
    change(cx, |st| st.sidebar_split = 200.);
    refresh(cx);
    let (places, tabs) = (height(cx, PLACES), height(cx, LIST));

    click(cx, "tabs-header");
    let grown = height(cx, PLACES);
    assert!(
        grown > places + tabs * 0.8,
        "{places:?} and {tabs:?} of tabs -> {grown:?}"
    );
    assert!(!drawn(cx, "sidebar-split"), "no height to set");
    assert!(
        bounds(cx, "tabs-header").bottom() <= bounds(cx, "sidebar-foot").top(),
        "the heading stays in view"
    );

    // A tab opened meanwhile comes to the front without opening the list.
    open_tab(&ws, cx, 12);
    assert!(current(cx).tabs_folded && !drawn(cx, LIST));

    click(cx, "tabs-header");
    assert!(near(current(cx).sidebar_split.into(), px(200.)));
    assert!(near(height(cx, PLACES), places));
    assert!(near(height(cx, LIST), tabs));
    let (list, front) = (bounds(cx, LIST), bounds(cx, "tab-12"));
    assert!(
        front.top() >= list.top() - px(1.) && front.bottom() <= list.bottom() + px(1.),
        "{front:?} in {list:?}"
    );
}

/// In a window where the drives fill the room the folded tabs left, opening them gives the list
/// its room back: they don't stay the stack drawn where there is hardly any.
#[gpui::test]
fn opened_again_the_tabs_are_a_list_and_no_stack(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, 6, 0, 560.);
    let (places, tabs) = (height(cx, PLACES), height(cx, LIST));
    click(cx, "tabs-header");
    let room = bounds(cx, "tab-list-end").bottom() - bounds(cx, "tabs-header").bottom();
    assert!(room < px(60.), "the drives fill it: {room:?}");
    click(cx, "tabs-header");
    assert!(!drawn(cx, "tab-stack"));
    assert!(near(height(cx, PLACES), places));
    assert!(near(height(cx, LIST), tabs));
}

/// Folded with hardly any room under the heading, the window comes to rest: the check of the open
/// list's room (`Sidebar::room_check`), which would be a stack's there, isn't asked.
#[gpui::test]
fn the_window_comes_to_rest_with_the_tabs_folded(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, 6, 0, 560.);
    for folded in [true, false] {
        click(cx, "tabs-header");
        assert_eq!(current(cx).tabs_folded, folded);
        let mut frames = 0;
        while cx.update(gpui::Window::simulate_next_frame) > 0 {
            cx.run_until_parked();
            frames += 1;
            assert!(frames < 30, "folded {folded}: never comes to rest");
        }
    }
}

/// With the tabs first, or between two lists of sections, the ones under them move up.
#[gpui::test]
fn the_sections_under_the_folded_tabs_move_up(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, 12, 25, 700.);
    for order in [
        ["tabs", "home", "favorites", "this_pc", "network"],
        ["home", "this_pc", "tabs", "favorites", "network"],
    ] {
        change(cx, move |st| {
            st.sidebar_order = order.map(String::from).to_vec();
        });
        refresh(cx);
        let below = "sidebar-places-below";
        let (open, tabs) = (bounds(cx, below), height(cx, LIST));
        click(cx, "tabs-header");
        let folded = bounds(cx, below);
        assert!(
            folded.top() < open.top() - tabs * 0.8 && folded.size.height > open.size.height,
            "{order:?}: {open:?} -> {folded:?}"
        );
        click(cx, "tabs-header");
        let again = bounds(cx, below);
        assert!(
            near(again.top(), open.top()) && near(again.size.height, open.size.height),
            "{order:?}: {open:?} -> {again:?}"
        );
    }
}

/// With workspaces saved a click folds the tabs too; their list opens from the current one's icon
/// in the bottom row.
#[gpui::test]
fn with_workspaces_saved_a_click_folds_the_tabs_too(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx, 2, 0, 900.);
    save_workspace(cx, "W");
    refresh(cx);
    click(cx, "tabs-header");
    assert!(current(cx).tabs_folded);
    assert_eq!(side_menus::labels(cx), None, "no list");

    click(cx, "foot-workspace W");
    let rows = side_menus::labels(cx).expect("the list");
    assert!(rows.contains(&"W".to_owned()), "{rows:?}");
}
