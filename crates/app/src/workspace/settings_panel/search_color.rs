// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › the search boxes' colors (fork: `docs/fork/search-box-color.md`): a
//! sample of a search box as it is drawn, then the fill and the text color, each a row of its own
//! under it (as the Details header's, `header_colors.rs`), so each is reset and found on its own.

use gpui::{AnyElement, Context, div, prelude::*, svg};
use rust_i18n::t;

use super::color_pick::Pick;
use super::header_colors::sub_row_over;
use super::hidden_color::warning;
use super::rows::row_over;
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::theme;

/// The sample is no wider than a search box at rest in a narrow window.
fn sample_max_w() -> gpui::Pixels {
    theme::scaled_px(320.)
}

/// The card's title: what it is about, the sample, and a warning when the text is faint on the
/// fill.
pub(super) fn search_colors(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::Search,
        t!("settings.search_colors"),
        Some(t!("settings.search_colors_desc")),
        None,
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(sample())
            .children(
                (!theme::search_text_readable())
                    .then(|| warning("search-colors-faint", t!("settings.search_colors_faint"))),
            )
            .into_any_element(),
    )
}

pub(super) fn search_background(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(
        Pick::SearchBackground,
        t!("settings.search_background"),
        p,
        cx,
    )
}

pub(super) fn search_text(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(Pick::SearchText, t!("settings.search_text"), p, cx)
}

/// An empty search box and one with something typed in it, as the top bar draws them now.
fn sample() -> AnyElement {
    let field = |typed: bool, selector: &'static str| {
        let (text, color) = if typed {
            (t!("settings.search_colors_sample"), theme::search_text())
        } else {
            (t!("filter.placeholder"), theme::search_text_subtle())
        };
        crate::components::search_frame(false, typed)
            .debug_selector(move || selector.to_owned())
            .w_full()
            .max_w(sample_max_w())
            .text_size(theme::fs_14())
            .child(
                svg()
                    .path(Icon::Search.path())
                    .size(theme::icon())
                    .flex_none()
                    .text_color(if typed {
                        theme::search_text_muted()
                    } else {
                        theme::search_text_subtle()
                    }),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(color)
                    .child(text.into_owned()),
            )
    };
    div()
        .flex()
        .flex_wrap()
        .gap(theme::s_8())
        .child(field(false, "search-colors-sample-empty"))
        .child(field(true, "search-colors-sample"))
        .into_any_element()
}
