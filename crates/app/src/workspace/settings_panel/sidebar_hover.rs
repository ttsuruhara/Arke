// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance › the hover of the sidebar's places (fork:
//! `docs/fork/sidebar-hover-color.md`): as the file list's (`file_hover.rs`), on its own. The
//! sample is on the sidebar's background, with the current place's mark for the selection.

use gpui::{AnyElement, Context, div, prelude::*};
use rust_i18n::t;

use super::color_pick::Pick;
use super::file_hover::{opacity_label, sample_rows};
use super::header_colors::sub_row_over;
use super::hidden_color::warning;
use super::rows::{choice, row_over, sub_row};
use super::{Page, SettingsPanel};
use crate::assets::Icon;
use crate::settings::SidebarHoverOpacity;
use crate::theme;

/// The card's title: what it is about, the sample, and the warnings.
pub(super) fn sidebar_hover(_: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::Sidebar,
        t!("settings.sidebar_hover"),
        Some(t!("settings.sidebar_hover_desc")),
        None,
        div()
            .flex()
            .flex_col()
            .gap(theme::s_12())
            .child(sample())
            .children(
                (!theme::sidebar_hover_visible())
                    .then(|| warning("sidebar-hover-faint", t!("settings.file_hover_faint"))),
            )
            .children((!theme::sidebar_hover_apart_from_here()).then(|| {
                warning(
                    "sidebar-hover-like-here",
                    t!("settings.sidebar_hover_like_here"),
                )
            }))
            .children((!theme::sidebar_hover_readable()).then(|| {
                warning(
                    "sidebar-hover-hard-to-read",
                    t!("settings.sidebar_hover_hard_to_read"),
                )
            }))
            .into_any_element(),
    )
}

pub(super) fn sidebar_hover_opacity(p: &Page<'_>, _: &mut Context<SettingsPanel>) -> AnyElement {
    let color = p.s.sidebar_hover_color;
    sub_row(
        t!("settings.sidebar_hover_opacity"),
        choice(
            "sidebar-hover-opacity",
            &SidebarHoverOpacity::OPTIONS.map(|v| (v, opacity_label(v.percent(), color))),
            p.s.sidebar_hover_opacity,
            |s, v| s.sidebar_hover_opacity = v,
            p.ui,
        ),
    )
}

pub(super) fn sidebar_hover_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    sub_row_over(
        Pick::SidebarHover,
        t!("settings.sidebar_hover_color"),
        p,
        cx,
    )
}

/// A place at rest, under the pointer and the current one, on the sidebar's background.
fn sample() -> AnyElement {
    sample_rows(
        theme::sidebar_ground(),
        [
            (
                t!("settings.file_hover_sample_rest"),
                None,
                "sidebar-hover-sample-rest",
            ),
            (
                t!("settings.file_hover_sample_hovered"),
                Some(theme::sidebar_hover()),
                "sidebar-hover-sample",
            ),
            (
                t!("settings.sidebar_hover_sample_here"),
                Some(theme::selection()),
                "sidebar-hover-sample-here",
            ),
        ],
    )
}
