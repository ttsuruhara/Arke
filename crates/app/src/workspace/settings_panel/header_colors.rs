// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › the Details header's colors and its column dividers (fork:
//! `docs/fork/details-column-appearance.md`): a sample of the header as it is drawn, then the
//! background, the text color, whether the lines between the columns show and their color, each a
//! row of its own under it, so each is reset and found on its own.

use std::borrow::Cow;

use gpui::{AnyElement, Context, div, prelude::*, px, svg};
use rust_i18n::t;

use super::color_pick::{Pick, chosen_label, picker};
use super::hidden_color::warning;
use super::rows::{needs, row_over, sub_row, switch};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::theme;

/// The card's title: what it is about, the sample, and a warning when the names are faint on the
/// background.
pub(super) fn header_colors(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::ViewList,
        t!("settings.header_colors"),
        Some(t!("settings.header_colors_desc")),
        None,
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(sample())
            .children(
                (!theme::header_text_readable())
                    .then(|| warning("header-colors-faint", t!("settings.header_colors_faint"))),
            )
            .into_any_element(),
    )
}

pub(super) fn header_background(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(
        Pick::HeaderBackground,
        t!("settings.header_background"),
        p,
        cx,
    )
}

pub(super) fn header_text(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(Pick::HeaderText, t!("settings.header_text"), p, cx)
}

pub(super) fn header_dividers(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row(
        t!("settings.header_dividers"),
        switch("header-dividers", p.s.detail_column_dividers.0, |st| {
            st.detail_column_dividers.0 = !st.detail_column_dividers.0;
        }),
    )
}

/// The dividers' color: dimmed while they are off, keeping the chosen one for when they are back.
pub(super) fn header_divider_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    needs(
        p.s.detail_column_dividers.0,
        sub_row_over(Pick::Divider, t!("settings.header_divider_color"), p, cx),
    )
}

/// One of the card's colors: its name and current choice on a line, the swatches under it. The
/// search boxes' card (`search_color.rs`) lays its colors out the same.
pub(super) fn sub_row_over(
    pick: Pick,
    title: Cow<'static, str>,
    p: &Page<'_>,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    let chosen = div()
        .text_size(theme::fs_12())
        .text_color(theme::text_muted())
        .child(chosen_label(pick, p.s))
        .into_any_element();
    div()
        .flex()
        .flex_col()
        .child(sub_row(title, chosen))
        .child(
            div()
                .pl(theme::s_16() + super::rows::icon_col() + theme::s_16())
                .pr(theme::s_16())
                .pb(theme::s_16())
                .child(picker(pick, p, cx)),
        )
        .into_any_element()
}

/// "Name ↑ | Modified | Size" as the Details header draws it now: its background (or the
/// list's), text color, sort arrow and dividers.
fn sample() -> AnyElement {
    let text = theme::header_text();
    let cell = |label: Cow<'static, str>| {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .child(label.into_owned())
    };
    let divider =
        || theme::header_divider().map(|color| div().flex_none().w(px(1.)).h_full().bg(color));
    let name = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(theme::s_4())
        // The column it is sorted by, as the header shows it.
        .text_color(theme::header_text_custom().unwrap_or_else(theme::text))
        .font_weight(theme::FW_STRONG)
        .child(div().min_w_0().truncate().child(t!("col.name").into_owned()))
        .child(
            svg()
                .path(Icon::ChevronRight.path())
                .size(theme::icon_sm())
                .flex_none()
                .text_color(text)
                .with_transformation(gpui::Transformation::rotate(gpui::radians(
                    -std::f32::consts::FRAC_PI_2,
                ))),
        );
    div()
        .debug_selector(|| "header-colors-sample".to_owned())
        .flex()
        .items_center()
        .gap(theme::s_8())
        .h(theme::h_header())
        .px(theme::s_12())
        .rounded(theme::r_8())
        .border_1()
        .border_color(theme::line())
        .overflow_hidden()
        .bg(theme::header_bg_custom()
            .map_or_else(|| theme::surface().into(), Into::<gpui::Background>::into))
        .text_size(theme::fs_12())
        .text_color(text)
        .child(name)
        .children(divider())
        .child(cell(t!("col.modified")))
        .children(divider())
        .child(cell(t!("col.size")))
        .into_any_element()
}
