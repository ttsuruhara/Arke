// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for the fork's hover of the sidebar's places (`docs/fork/sidebar-hover-color.md`):
//! what is drawn under the pointer on each kind of place, and Settings' rows for it.

use gpui::{Modifiers, Rgba};

use super::kit::{change, draw_until as settle, refresh};
use super::settings_reset::{click_at, reset_name, settings_with};
use super::sidebar_tree::{fs, window_at};
use super::*;
use crate::settings::{HoverColor, Settings, SettingsStore};
use crate::theme;

const BLUE: u32 = 0x0000_78d4;

fn at(cx: &mut VisualTestContext, selector: &str) -> gpui::Point<gpui::Pixels> {
    let id: &'static str = Box::leak(selector.to_owned().into_boxed_str());
    cx.debug_bounds(id)
        .unwrap_or_else(|| panic!("no {selector}"))
        .center()
}

/// Whether `fill` is drawn under the pointer once it is on `selector`.
fn fills(cx: &mut VisualTestContext, selector: &str, fill: Rgba) -> bool {
    let point = at(cx, selector);
    cx.simulate_mouse_move(point, None, Modifiers::default());
    refresh(cx);
    let (scale, quads) = cx.update(|window, _| (window.scale_factor(), window.painted_quads()));
    let (x, y) = (point.x.scale(scale).0, point.y.scale(scale).0);
    let fill = gpui::Background::from(fill);
    quads.iter().any(|q| {
        let b = q.bounds;
        q.background == fill
            && (b.origin.x.0..b.origin.x.0 + b.size.width.0).contains(&x)
            && (b.origin.y.0..b.origin.y.0 + b.size.height.0).contains(&y)
    })
}

/// A window on `C:\work` with a tile, a folder and a file in the favorites' list, the Recycle Bin
/// and the drive's folders.
fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (_ws, cx) = window_at(cx, fs(), r"C:\work");
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(1000.)));
    change(cx, |s| {
        s.favorites = Some(vec![PathBuf::from(r"C:\music")]);
        s.pinned = vec![
            PathBuf::from(r"C:\work\reports\2026"),
            PathBuf::from(r"C:\work\reports\2026\q4.pdf"),
        ];
        s.favorite_files = vec![PathBuf::from(r"C:\work\reports\2026\q4.pdf")];
        // The Recycle Bin as a row among the places, not a button at the foot.
        s.recycle_pinned = true;
        s.sidebar_foot = Some(vec!["settings".to_owned()]);
    });
    settle(cx, "the tree and the favorites", |cx| {
        [
            "sidebar music",
            "sidebar 2026",
            "sidebar q4.pdf",
            "tile music",
        ]
        .iter()
        .all(|&id| cx.debug_bounds(id).is_some())
    });
    cx
}

const ROWS: [&str; 5] = [
    "open-home",
    "sidebar 2026",
    "sidebar q4.pdf",
    "open-recycle",
    "sidebar music",
];

/// Left alone, rows and tiles keep the theme's two washes; a chosen color and opacity fill them
/// all alike, and not the file list, the buttons at the foot or the rail's.
#[gpui::test]
#[cfg_attr(not(windows), ignore = "Windows drive letters")]
fn the_chosen_hover_fills_every_place_and_nothing_else(cx: &mut TestAppContext) {
    let cx = window(cx);
    for row in ROWS {
        assert!(fills(cx, row, theme::wash()), "{row}: the theme's");
    }
    assert!(fills(cx, "tile music", theme::wash_strong()));

    change(cx, |s| {
        s.sidebar_hover_color = HoverColor::Color(BLUE);
        s.sidebar_hover_opacity = Some(20).try_into().unwrap();
    });
    let chosen = Rgba {
        a: 0.2,
        ..gpui::rgb(BLUE)
    };
    for place in ROWS.into_iter().chain(["tile music"]) {
        assert!(fills(cx, place, chosen), "{place}: the chosen");
    }
    assert_eq!(theme::file_hover(), theme::wash(), "the file list's own");
    assert!(!fills(cx, "open-settings", chosen), "a button");

    change(cx, |s| s.sidebar_collapsed = true);
    refresh(cx);
    let home = format!("rail {}", t!("home.title"));
    for place in [home.as_str(), "rail music", "rail 2026", "rail q4.pdf"] {
        assert!(fills(cx, place, chosen), "{place}: the chosen");
    }
    let settings = format!("rail {}", t!("settings.title"));
    assert!(!fills(cx, &settings, chosen), "a button of the rail");
}

/// Settings: the sample, the opacity from the keyboard, the accent among its own swatches, and
/// the warnings. The file list's hover stays as it was, and each row is reset on its own.
#[gpui::test]
fn sidebar_hover_is_set_apart_from_the_file_lists(cx: &mut TestAppContext) {
    let (_ws, cx) = settings_with(cx, |s| s.theme = crate::settings::ThemeMode::Light);
    let settings = |cx: &mut VisualTestContext| -> Settings {
        cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.clone())
    };
    settings_category(cx, &t!("settings.appearance"));
    for id in [
        "sidebar-hover-sample-rest",
        "sidebar-hover-sample",
        "sidebar-hover-sample-here",
    ] {
        assert!(cx.debug_bounds(id).is_some(), "{id}");
    }
    let like_here = |cx: &mut VisualTestContext| cx.debug_bounds("sidebar-hover-like-here");
    assert!(like_here(cx).is_none());

    let key = "sidebar-hover-opacity";
    click_at(cx, key.to_owned());
    cx.simulate_keystrokes("down down down enter");
    cx.run_until_parked();
    assert_eq!(settings(cx).sidebar_hover_opacity.percent(), Some(10));
    assert_eq!(settings(cx).file_hover_opacity.percent(), None);
    assert!(like_here(cx).is_some(), "10% is the light theme's mark");
    click_at(cx, key.to_owned());
    cx.simulate_keystrokes("down down down enter");
    cx.run_until_parked();
    assert_eq!(settings(cx).sidebar_hover_opacity.percent(), Some(25));
    assert!(like_here(cx).is_none());

    // The second accent swatch: the first is the file list's.
    screen::connect(cx);
    let accent = screen::Screen::read(cx)
        .with_role("RadioButton")
        .filter(|n| n.label() == t!("settings.accent"))
        .nth(1)
        .expect("the sidebar's hover should offer the accent")
        .id();
    cx.simulate_a11y_action(accent, gpui::AccessibleAction::Click);
    cx.run_until_parked();
    assert_eq!(settings(cx).sidebar_hover_color, HoverColor::Accent);
    assert_eq!(settings(cx).file_hover_color, HoverColor::Default);

    assert!(cx.debug_bounds("sidebar-hover-hard-to-read").is_none());
    change(cx, |s| {
        s.theme = crate::settings::ThemeMode::Dark;
        s.dark_shade = crate::settings::DarkShade::Gray;
        s.sidebar_hover_color = HoverColor::Default;
    });
    assert!(cx.debug_bounds("sidebar-hover-hard-to-read").is_some());
    change(cx, |s| s.sidebar_hover_color = HoverColor::Accent);

    screen::click(cx, &reset_name("settings.sidebar_hover_opacity"));
    assert_eq!(settings(cx).sidebar_hover_opacity.percent(), None);
    assert_eq!(settings(cx).sidebar_hover_color, HoverColor::Accent);
    screen::click(cx, &reset_name("settings.sidebar_hover_color"));
    assert_eq!(settings(cx).sidebar_hover_color, HoverColor::Default);
}
