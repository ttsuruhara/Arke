// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The searches used before in the folder searched, offered by the search panel while the box is
//! empty (`folder_searches.rs` keeps them; fork: `docs/fork/folder-search-terms.md`).
//!
//! The list filters with every character typed, so a search counts as used only once a result is
//! opened from the box, or the box is left with the search still in it. Clearing it, or going to
//! another folder over it, drops it.

use std::path::{Path, PathBuf};

use gpui::{
    AnyElement, App, ClickEvent, Context, Focusable, Pixels, SharedString, Window, div, prelude::*,
};
use rust_i18n::t;

use super::scope::{PanelItem, Scope};
use super::top_bar::text_width;
use super::{Explorer, NavKind};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::folder_searches::{FolderSearchStore, MAX_SEARCHES};
use crate::theme;
use crate::workspace::TooltipBelowExt as _;

/// Height of the window that the search panel takes without any recent search, from the top of the
/// window: the box above it, its other sections (their longest text on two lines) and the section's
/// heading.
fn panel_height() -> Pixels {
    theme::scaled_px(440.)
}

/// How much lower the panel starts under the box in the path bar.
fn path_box_drop() -> Pixels {
    theme::scaled_px(42.)
}

impl Explorer {
    /// Sets how many recent searches the panel shows: as many as fit below the box. A taller panel
    /// would move up over the box, hiding what is typed.
    pub(super) fn fit_recent_searches(&self, window: &Window) {
        let drop = if self.display.search_in_path {
            path_box_drop()
        } else {
            Pixels::ZERO
        };
        let room = window.viewport_size().height - panel_height() - drop;
        let rows = (room / theme::h_ctl_md()).floor().max(0.) as usize;
        self.panel.recent_room.set(rows.min(MAX_SEARCHES));
    }

    /// The folder the box searches, which its searches are kept under; `None` for the whole PC.
    fn searched_folder(&self) -> Option<&Path> {
        if self.scope() == Scope::Computer {
            return None;
        }
        self.search
            .within
            .as_deref()
            .or_else(|| self.current_path())
    }

    /// The searches the panel offers, newest first: only while the box is empty, and
    /// as many as fit in the window.
    pub(super) fn recent_searches<'a>(&self, cx: &'a App) -> &'a [String] {
        if !self.query.is_empty() {
            return &[];
        }
        let all = self
            .searched_folder()
            .map_or(&[][..], |folder| FolderSearchStore::offered(folder, cx));
        &all[..all.len().min(self.panel.recent_room.get())]
    }

    /// The search in the box was used: it is remembered for its folder. One that found nothing
    /// isn't (a slip of the keys), nor one whose folder is still opening.
    pub(crate) fn note_search(&mut self, cx: &mut Context<Self>) {
        let opening = self
            .pending
            .as_ref()
            .is_some_and(|p| p.kind != NavKind::Refresh);
        if opening || self.nothing_to_search() || self.list_len() == 0 {
            return;
        }
        let Some(folder) = self.searched_folder().map(Path::to_path_buf) else {
            return;
        };
        let text = self.query.trim().to_owned();
        let noted = self.search.noted.take();
        if noted.as_ref() == Some(&text) {
            self.search.noted = noted;
            return;
        }
        // Typed on since it was noted: the longer search takes its place.
        let shorter = noted.filter(|old| text.starts_with(old.as_str()));
        let new = FolderSearchStore::record(&folder, &text, shorter.as_deref(), cx);
        self.search.noted = new.then_some(text);
    }

    /// The keyboard left the search box. Its own panel and edit menu are part of it, and so is
    /// another window in front: the keyboard comes back to the box after them.
    pub(super) fn search_box_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.filter_input.read(cx);
        if !window.is_window_active()
            || input.focus_handle(cx).is_focused(window)
            || input.menu_open()
            || self.panel.focus.is_focused(window)
        {
            return;
        }
        self.note_search(cx);
    }

    /// Recent search `ix` goes back into the box, its conditions as tokens, and searches in the
    /// scope chosen. The panel closes as when typing.
    pub(super) fn pick_recent(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(text) = self.recent_searches(cx).get(ix).cloned() else {
            return;
        };
        self.write_query(text, None, true, window, cx);
        self.panel.strip_open = false;
        self.panel.menu = None;
        cx.notify();
    }

    /// Recent search `ix` is forgotten.
    pub(super) fn forget_recent(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(text) = self.recent_searches(cx).get(ix).cloned() else {
            return;
        };
        let Some(folder): Option<PathBuf> = self.searched_folder().map(Path::to_path_buf) else {
            return;
        };
        FolderSearchStore::global(cx).update(cx, |s, cx| s.remove(&folder, &text, cx));
        cx.notify();
    }

    /// The "Recent searches" section of the panel, `width` wide inside; `None` with none to
    /// offer. `cursor` is the keyboard position while the panel has focus.
    pub(super) fn render_recent_searches(
        &self,
        cursor: Option<PanelItem>,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let recent = self.recent_searches(cx).to_vec();
        if recent.is_empty() {
            return None;
        }
        let rows = recent.into_iter().enumerate().map(|(ix, text)| {
            let at = cursor == Some(PanelItem::Recent(ix));
            Self::recent_row(ix, text.into(), at, width, window, cx)
        });
        let rows: Vec<AnyElement> = rows.collect();
        Some(
            div()
                .flex()
                .flex_col()
                .child(super::scope::panel_heading(t!("search.recent"), None))
                .child(
                    div()
                        .id("recent-searches")
                        .a11y(gpui::Role::Group, t!("search.recent"))
                        .flex()
                        .flex_col()
                        .children(rows),
                )
                .into_any_element(),
        )
    }

    fn recent_row(
        ix: usize,
        text: SharedString,
        at: bool,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let remove = crate::components::IconButton::new(
            ("recent-search-remove", ix),
            Icon::Close,
            t!("search.recent_remove", name = text),
        )
        .size(crate::components::IconButtonSize::Small)
        .into_div()
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
            cx.stop_propagation();
            this.forget_recent(ix, cx);
        }));
        // What the × and the gap before it take of the row.
        let room = width - theme::s_24() - theme::s_8();
        let cut = text_width(&text, theme::fs_13(), gpui::FontWeight::NORMAL, window) > room;
        div()
            .id(("recent-search", ix))
            .a11y(gpui::Role::Button, text.clone())
            .aria_keyshortcuts("Delete")
            .when(at, gpui::StatefulInteractiveElement::aria_active_descendant)
            // The text lines up with the rest of the panel; hover and focus reach past it.
            .mx(-theme::s_8())
            .pl(theme::s_8())
            .pr(theme::s_4())
            .h(theme::h_ctl_md())
            .flex()
            .items_center()
            .gap(theme::s_8())
            .rounded(theme::r_8())
            .cursor_pointer()
            .text_size(theme::fs_13())
            .text_color(theme::text())
            .hover(|s| s.bg(theme::wash()))
            .when(at, |d| d.shadow(theme::focus_ring()))
            .when(cut, |d| d.tooltip_below(text.to_string()))
            .child(div().flex_1().min_w_0().truncate().child(text))
            .child(remove)
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.pick_recent(ix, window, cx);
            }))
            .into_any_element()
    }
}
