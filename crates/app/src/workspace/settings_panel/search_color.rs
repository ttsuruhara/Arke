//! Settings › Appearance › the search boxes' fill (fork: `docs/fork/search-box-color.md`): the
//! color's swatches and code (`color_pick.rs`), then a sample of a search box with something typed
//! in it, with a warning when the text is faint on the chosen fill.

use gpui::{AnyElement, Context, div, prelude::*, svg};
use rust_i18n::t;

use super::color_pick::{Pick, label, picker};
use super::hidden_color::warning;
use super::rows::row_over;
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::theme;

/// The sample is no wider than a search box at rest in a narrow window.
fn sample_max_w() -> gpui::Pixels {
    theme::scaled_px(320.)
}

pub(super) fn search_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let current = p.s.search_box_background.color();
    row_over(
        Icon::Search,
        t!("settings.search_background"),
        Some(t!("settings.search_background_desc")),
        Some(label(Pick::SearchBackground, current)),
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(picker(Pick::SearchBackground, p, cx))
            .child(sample())
            .children((!theme::search_text_readable()).then(|| {
                warning(
                    "search-background-faint",
                    t!("settings.search_background_faint"),
                )
            }))
            .into_any_element(),
    )
}

/// A search box not in use with something typed in it, as the top bar draws it now.
fn sample() -> AnyElement {
    crate::components::search_frame(false, true)
        .debug_selector(|| "search-background-sample".to_owned())
        .max_w(sample_max_w())
        .text_size(theme::fs_14())
        .child(
            svg()
                .path(Icon::Search.path())
                .size(theme::icon())
                .flex_none()
                .text_color(theme::text_muted()),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_color(theme::text())
                .child(t!("settings.search_background_sample").into_owned()),
        )
        .into_any_element()
}
