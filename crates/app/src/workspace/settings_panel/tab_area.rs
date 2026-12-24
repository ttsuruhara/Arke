// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › what is behind the tabs (fork: `docs/fork/tab-area-color.md`): the
//! color's swatches and code (`color_pick.rs`), with a warning when the titles of the tabs not in
//! use are faint on it. No sample: the window's own tabs show it as it is picked.

use gpui::{AnyElement, Context, div, prelude::*};
use rust_i18n::t;

use super::color_pick::{Pick, label, picker};
use super::hidden_color::warning;
use super::rows::row_over;
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::theme;

pub(super) fn tab_area_background(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::TabsSide,
        t!("settings.tab_area_background"),
        Some(t!("settings.tab_area_background_desc")),
        Some(label(Pick::TabArea, p.s.tab_area_background.color())),
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(picker(Pick::TabArea, p, cx))
            .children(
                (!theme::tab_area_readable())
                    .then(|| warning("tab-area-faint", t!("settings.tab_area_faint"))),
            )
            .into_any_element(),
    )
}
