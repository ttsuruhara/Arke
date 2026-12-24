// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Fork (`docs/fork/details-column-appearance.md`): the Details header's chosen background and
//! the lines between its columns.

use super::*;
use crate::prefs::Col;
use crate::settings::{HeaderColor, OnByDefault, Settings, SettingsStore};
use gpui::{Bounds, Pixels, px};

fn open_list(cx: &mut TestAppContext) -> (Entity<Explorer>, &mut VisualTestContext) {
    let fs = FakeFs::new();
    fs.insert_many(r"C:\h", 4);
    let (ws, cx) = setup_workspace_with(cx, fs, Arc::default(), r"C:\h");
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\h"));
    cx.simulate_resize(gpui::size(px(1400.), px(800.)));
    cx.run_until_parked();
    (view, cx)
}

fn change(cx: &mut VisualTestContext, f: impl FnOnce(&mut Settings)) {
    cx.update(|_, cx| SettingsStore::global(cx).update(cx, |s, cx| s.update(f, cx)));
    cx.run_until_parked();
}

fn divider(cx: &mut VisualTestContext, col: Col) -> Option<Bounds<Pixels>> {
    let selector: &'static str =
        Box::leak(format!("header-divider-{}", col.key()).into_boxed_str());
    cx.debug_bounds(selector)
}

/// A line the header's height between each two columns shown, none after the last; turned off,
/// none at all (the columns keep their short resize marks).
#[gpui::test]
fn dividers_mark_only_the_borders_between_columns(cx: &mut TestAppContext) {
    let (view, cx) = open_list(cx);
    let header = cx.debug_bounds("details-header-box").expect("header drawn");
    let columns = view.update(cx, |v, _| v.header_columns_for_test());
    assert!(columns.len() > 2, "{columns:?}");
    let (last, _, _) = *columns.last().unwrap();
    for pair in columns.windows(2) {
        let ((col, _, right), (_, next_left, _)) = (pair[0], pair[1]);
        let line = divider(cx, col).unwrap_or_else(|| panic!("no line after {col:?}"));
        assert!(
            (line.top() - header.top()).abs() < px(1.) && line.bottom() <= header.bottom(),
            "{col:?}: {line:?} in {header:?}"
        );
        assert!(line.size.height > header.size.height - px(2.), "{col:?}");
        let x = line.center().x - header.left();
        assert!(
            right <= x && x <= next_left,
            "{col:?}: {x:?} not in {right:?}..{next_left:?}"
        );
    }
    assert_eq!(divider(cx, last), None, "nothing after the last column");

    change(cx, |s| s.detail_column_dividers = OnByDefault(false));
    for (col, _, _) in &columns {
        assert_eq!(divider(cx, *col), None, "{col:?} with the lines off");
    }
    change(cx, |s| s.detail_column_dividers = OnByDefault(true));
    assert!(divider(cx, columns[0].0).is_some(), "back on");
}

/// A chosen background fills the whole band, past the columns' clip to the list's edge; the
/// theme's leaves the band out.
#[gpui::test]
fn a_chosen_background_fills_the_whole_header(cx: &mut TestAppContext) {
    let (_view, cx) = open_list(cx);
    assert!(cx.debug_bounds("details-header-band").is_none());
    change(cx, |s| {
        s.detail_header_background = HeaderColor::Color(0x0030_343b);
    });
    let band = cx.debug_bounds("details-header-band").expect("band drawn");
    let header = cx.debug_bounds("details-header-box").expect("header drawn");
    assert_eq!(band.top(), header.top());
    assert_eq!(band.size.height, header.size.height);
    assert!(
        band.left() <= header.left() && band.right() > header.right(),
        "{band:?} {header:?}"
    );
    change(cx, |s| s.detail_header_background = HeaderColor::Default);
    assert!(cx.debug_bounds("details-header-band").is_none());
}
