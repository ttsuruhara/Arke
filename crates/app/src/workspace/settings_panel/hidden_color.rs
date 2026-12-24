// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › the name color of hidden items (fork: `docs/fork/hidden-file-color.md`):
//! the color's swatches and code (`color_pick.rs`), then a sample of a normal and a hidden name on
//! the list's background, with a warning when the chosen color is faint on it.

use std::borrow::Cow;

use gpui::{AnyElement, Context, div, prelude::*, svg};
use rust_i18n::t;

use super::color_pick::{Pick, label, picker};
use super::rows::row_over;
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::theme;

pub(super) fn hidden_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let current = p.s.hidden_file_color.color();
    row_over(
        Icon::EyeOff,
        t!("settings.hidden_color"),
        Some(t!("settings.hidden_color_desc")),
        Some(label(Pick::Hidden, current)),
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(picker(Pick::Hidden, p, cx))
            .child(sample())
            .children(
                current
                    .filter(|&c| !theme::hidden_text_readable(c))
                    .map(|_| warning("hidden-color-faint", t!("settings.hidden_color_faint"))),
            )
            .into_any_element(),
    )
}

/// A normal and a hidden name on the list's background, as the list draws them.
fn sample() -> AnyElement {
    let name = |text: Cow<'static, str>, color: gpui::Rgba, selector: &'static str| {
        div()
            .debug_selector(move || selector.to_owned())
            .truncate()
            .text_color(color)
            .child(text.into_owned())
    };
    div()
        .flex()
        .flex_col()
        .gap(theme::s_4())
        .px(theme::s_12())
        .py(theme::s_8())
        .rounded(theme::r_8())
        .border_1()
        .border_color(theme::line())
        .bg(theme::surface())
        .text_size(theme::fs_14())
        .child(name(
            t!("settings.hidden_color_sample_normal"),
            theme::text(),
            "hidden-color-sample-normal",
        ))
        .child(name(
            t!("settings.hidden_color_sample_hidden"),
            theme::text_hidden(),
            "hidden-color-sample-hidden",
        ))
        .into_any_element()
}

/// A chosen color is faint where it is drawn: said, not prevented.
pub(super) fn warning(selector: &'static str, text: Cow<'static, str>) -> AnyElement {
    div()
        .debug_selector(move || selector.to_owned())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .text_size(theme::fs_12())
        .text_color(theme::text_muted())
        .child(
            svg()
                .path(Icon::Info.path())
                .size(theme::s_16())
                .flex_none()
                .text_color(theme::text_muted()),
        )
        .child(text.into_owned())
        .into_any_element()
}
