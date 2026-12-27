// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › the file list's hover (fork: `docs/fork/file-hover-color.md`): a
//! sample of a row at rest, under the pointer and selected, with warnings when the hover is faint
//! or close to the selection, then the opacity and the color, each a row of its own under it (as
//! the Details header's, `header_colors.rs`), so each is reset and found on its own.

use std::borrow::Cow;

use gpui::{AnyElement, Context, div, prelude::*};
use rust_i18n::t;

use super::color_pick::Pick;
use super::header_colors::sub_row_over;
use super::hidden_color::warning;
use super::rows::{choice, row_over, sub_row};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::settings::{HoverColor, HoverOpacity};
use crate::theme;

/// The card's title: what it is about, the sample, and the warnings.
pub(super) fn file_hover(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::ViewList,
        t!("settings.file_hover"),
        Some(t!("settings.file_hover_desc")),
        None,
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(sample())
            .children(
                (!theme::file_hover_visible())
                    .then(|| warning("file-hover-faint", t!("settings.file_hover_faint"))),
            )
            .children((!theme::file_hover_apart_from_selection()).then(|| {
                warning(
                    "file-hover-like-selection",
                    t!("settings.file_hover_like_selection"),
                )
            }))
            .into_any_element(),
    )
}

pub(super) fn file_hover_opacity(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let color = p.s.file_hover_color;
    sub_row(
        t!("settings.file_hover_opacity"),
        choice(
            "file-hover-opacity",
            &HoverOpacity::OPTIONS.map(|v| (v, opacity_label(v.percent(), color))),
            p.s.file_hover_opacity,
            |s, v| s.file_hover_opacity = v,
            p.ui,
        ),
    )
}

pub(super) fn file_hover_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(Pick::Hover, t!("settings.file_hover_color"), p, cx)
}

/// The opacity in words: the percentage, or "Default" with what it stands for with `color` in the
/// current theme ("Default (4.5%)"). The sidebar's hover says it the same way.
pub(super) fn opacity_label(percent: Option<u8>, color: HoverColor) -> Cow<'static, str> {
    if let Some(percent) = percent {
        return Cow::Owned(format!("{percent}%"));
    }
    let tenths = (theme::default_hover_alpha(color.tint()) * 1000.).round() / 10.;
    Cow::Owned(format!(
        "{} ({tenths}%)",
        t!("settings.header_color_default")
    ))
}

/// A row at rest, under the pointer and selected (with focus), on the list's background: Settings
/// takes the pointer and the focus from the list, so the sample shows what it can't.
fn sample() -> AnyElement {
    sample_rows(
        theme::surface(),
        [
            (
                t!("settings.file_hover_sample_rest"),
                None,
                "file-hover-sample-rest",
            ),
            (
                t!("settings.file_hover_sample_hovered"),
                Some(theme::file_hover()),
                "file-hover-sample",
            ),
            (
                t!("settings.file_hover_sample_selected"),
                Some(theme::file_selection(true)),
                "file-hover-sample-selected",
            ),
        ],
    )
}

/// Rows of a sample on `ground`: each its text, fill and test selector.
pub(super) fn sample_rows(
    ground: gpui::Rgba,
    rows: [(Cow<'static, str>, Option<gpui::Rgba>, &'static str); 3],
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .gap(theme::s_2())
        .p(theme::s_4())
        .rounded(theme::r_8())
        .border_1()
        .border_color(theme::line())
        .bg(ground)
        .text_size(theme::fs_14())
        .children(rows.map(|(text, bg, selector)| {
            div()
                .debug_selector(move || selector.to_owned())
                .rounded(theme::r_row())
                .when_some(bg, gpui::Styled::bg)
                .text_color(theme::text())
                .px(theme::s_8())
                .py(theme::s_2())
                .truncate()
                .child(text.into_owned())
        }))
        .into_any_element()
}
