// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Fork (`docs/fork/tab-area-color.md`): the color chosen for behind the tabs, in the sidebar and
//! on top, and its row in the settings.

use gpui::{Bounds, Focusable as _, Pixels, px, size};

use super::*;
use crate::settings::{Settings, SettingsStore, TabAreaColor, TabLayout, TabStripPlace};
use crate::workspace::ColorPick;

const BAND: &str = "tab-area-band";
const CHOSEN: TabAreaColor = TabAreaColor::Color(0x0030_343b);

fn settle(cx: &mut VisualTestContext) {
    for _ in 0..4 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
}

fn change(cx: &mut VisualTestContext, f: impl FnOnce(&mut Settings)) {
    cx.update(|_, cx| SettingsStore::global(cx).update(cx, |s, cx| s.update(f, cx)));
    settle(cx);
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} drawn"))
}

fn open(cx: &mut TestAppContext) -> (Entity<Workspace>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_many(r"C:\t", 4);
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::new(FakeShell::default()), r"C:\t");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\t"));
    cx.simulate_resize(size(px(1200.), px(900.)));
    settle(cx);
    (ws, cx)
}

/// Wherever the tabs are, nothing is behind them until a color is chosen; the chosen one fills
/// the list in the sidebar, the strip's own row, or the whole title row, and moves nothing.
#[gpui::test]
fn a_chosen_color_fills_the_tab_area_wherever_it_is(cx: &mut TestAppContext) {
    let (_ws, cx) = open(cx);
    for (layout, strip, area) in [
        (
            TabLayout::Vertical,
            TabStripPlace::OwnRow,
            "sidebar-tabs-frame",
        ),
        (TabLayout::Horizontal, TabStripPlace::OwnRow, "tab-strip"),
        (TabLayout::Horizontal, TabStripPlace::TitleBar, "title-row"),
    ] {
        change(cx, |st| {
            st.tab_layout = layout;
            st.tab_strip_place = strip;
            st.tab_area_background = TabAreaColor::Default;
        });
        assert!(cx.debug_bounds(BAND).is_none(), "{area}: the theme's");
        let (before, tab) = (bounds(cx, area), bounds(cx, "tab-0"));

        change(cx, |st| st.tab_area_background = CHOSEN);
        assert_eq!(bounds(cx, BAND), before, "{area}: all of it");
        assert_eq!(bounds(cx, area), before, "{area}: as large as before");
        assert_eq!(bounds(cx, "tab-0"), tab, "{area}: the tab stays");
    }
}

/// With too little room for the vertical tabs, their stack has the color.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "written with Windows paths")]
fn a_chosen_color_fills_the_tab_stack(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx);
    for _ in 0..6 {
        ws.update_in(cx, |ws, window, cx| {
            let at = ws.tab_views().count();
            ws.open_tab(PathBuf::from(r"C:\t"), at, true, window, cx);
        });
    }
    change(cx, |st| st.tab_area_background = CHOSEN);
    let mut height = 900.;
    while cx.debug_bounds("tab-stack").is_none() {
        height -= 20.;
        assert!(
            height > 200.,
            "the tabs stack before the window is this short"
        );
        cx.simulate_resize(size(px(1200.), px(height)));
        settle(cx);
    }
    assert_eq!(bounds(cx, BAND), bounds(cx, "tab-stack"));
}

/// The settings' row: its own Custom and code, a warning when the titles of the tabs not in use
/// are faint on the color, and "Theme default" takes the color away again.
#[gpui::test]
fn the_tab_area_color_is_picked_on_its_own(cx: &mut TestAppContext) {
    let (ws, cx) = open(cx);
    let settings = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.clone())
    };
    cx.dispatch_action(crate::workspace::OpenSettings);
    cx.run_until_parked();
    settings_category(cx, &t!("settings.appearance"));
    assert!(cx.debug_bounds("tab-area-faint").is_none());
    // The page's last Custom.
    screen::connect(cx);
    let custom = screen::Screen::read(cx)
        .with_role("Button")
        .filter(|n| n.label() == t!("settings.custom"))
        .map(|n| n.id())
        .last()
        .expect("a Custom button");
    cx.simulate_a11y_action(custom, gpui::AccessibleAction::Expand);
    cx.run_until_parked();
    assert!(cx.debug_bounds("tab-area-background-code").is_some());
    assert!(cx.debug_bounds("search-text-code").is_none());

    let input = read_settings(&ws, cx, |p, _| p.color_input_for_test(ColorPick::TabArea))
        .expect("the tab area's code");
    cx.update(|window, cx| {
        let handle = input.focus_handle(cx);
        window.focus(&handle, cx);
    });
    cx.simulate_input("#30343B");
    cx.run_until_parked();
    let s = settings(cx);
    assert_eq!(s.tab_area_background, CHOSEN);
    assert_eq!(s.search_box_background, TabAreaColor::Default);
    assert_eq!(
        crate::theme::tab_area_bg_custom(),
        Some(gpui::rgb(0x0030_343b))
    );

    // Mid grey: neither theme's muted titles read on it.
    change(cx, |st| {
        st.tab_area_background = TabAreaColor::Color(0x0080_8080);
    });
    assert!(cx.debug_bounds("tab-area-faint").is_some());
    change(cx, |st| st.tab_area_background = TabAreaColor::Default);
    assert!(cx.debug_bounds("tab-area-faint").is_none());
    assert_eq!(crate::theme::tab_area_bg_custom(), None);
}
