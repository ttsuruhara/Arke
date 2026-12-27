// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Settings › Appearance: a color that may be the theme's own or one the user picks (fork): the
//! name color of hidden items, the Details header's colors, the search boxes' colors, the tab
//! area's background and the file list's hover. "Default" (and, for the hover, the accent) and the accent's preset colors as one
//! radio group, then "Custom", which opens a hue strip and a
//! `#RRGGBB` code of its own. Each color has its own code box and keeps what is typed in it apart
//! from the others.

use std::borrow::Cow;
use std::rc::Rc;

use gpui::{AnyElement, ClickEvent, Context, Entity, Focusable as _, Window, div, prelude::*};
use rust_i18n::t;

use super::appearance::{accent_name, held};
use super::rows::set;
use super::tiles::{pick, radio_group, swatch, swatch_size};
use super::{Page, SettingsPanel};
use crate::a11y::A11yExt as _;
use crate::components::swatch_ring;
use crate::keynav::KeyStop as _;
use crate::settings::{Accent, ColorChoice, HoverColor, Settings, SettingsStore};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;

/// Hue strip step in degrees and number of steps (as the accent's).
const HUE_STEP: f32 = 10.;
const HUE_STEPS: usize = 36;

/// One of the colors picked this way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pick {
    /// The name color of hidden items (`docs/fork/hidden-file-color.md`).
    Hidden,
    /// The Details header's background (`docs/fork/details-column-appearance.md`).
    HeaderBackground,
    /// The Details header's text.
    HeaderText,
    /// The lines between the Details header's columns.
    Divider,
    /// The search boxes' fill (`docs/fork/search-box-color.md`).
    SearchBackground,
    /// The search boxes' text.
    SearchText,
    /// What is behind the tabs (`docs/fork/tab-area-color.md`).
    TabArea,
    /// The file list's hover (`docs/fork/file-hover-color.md`), which may also be the accent.
    Hover,
    /// The hover of the sidebar's places (`docs/fork/sidebar-hover-color.md`), as [`Self::Hover`].
    SidebarHover,
}

impl Pick {
    pub(super) const ALL: [Self; 9] = [
        Self::Hidden,
        Self::HeaderBackground,
        Self::HeaderText,
        Self::Divider,
        Self::SearchBackground,
        Self::SearchText,
        Self::TabArea,
        Self::Hover,
        Self::SidebarHover,
    ];

    /// Its place in [`Self::ALL`], which is that of its code box and radio group.
    pub(super) const fn ix(self) -> usize {
        self as usize
    }

    /// The start of its elements' ids and test selectors.
    const fn id(self) -> &'static str {
        match self {
            Self::Hidden => "hidden-color",
            Self::HeaderBackground => "header-background",
            Self::HeaderText => "header-text",
            Self::Divider => "header-divider",
            Self::SearchBackground => "search-background",
            Self::SearchText => "search-text",
            Self::TabArea => "tab-area-background",
            Self::Hover => "file-hover-color",
            Self::SidebarHover => "sidebar-hover-color",
        }
    }

    /// The hue strip and code are open (in `SettingsPanel::expanded`).
    pub(super) const fn custom_id(self) -> &'static str {
        match self {
            Self::Hidden => "hidden-color-custom",
            Self::HeaderBackground => "header-background-custom",
            Self::HeaderText => "header-text-custom",
            Self::Divider => "header-divider-custom",
            Self::SearchBackground => "search-background-custom",
            Self::SearchText => "search-text-custom",
            Self::TabArea => "tab-area-background-custom",
            Self::Hover => "file-hover-color-custom",
            Self::SidebarHover => "sidebar-hover-color-custom",
        }
    }

    const fn hue_id(self) -> &'static str {
        match self {
            Self::Hidden => "hidden-color-hue",
            Self::HeaderBackground => "header-background-hue",
            Self::HeaderText => "header-text-hue",
            Self::Divider => "header-divider-hue",
            Self::SearchBackground => "search-background-hue",
            Self::SearchText => "search-text-hue",
            Self::TabArea => "tab-area-background-hue",
            Self::Hover => "file-hover-color-hue",
            Self::SidebarHover => "sidebar-hover-color-hue",
        }
    }

    const fn swatches_id(self) -> &'static str {
        match self {
            Self::Hidden => "hidden-color-swatches",
            Self::HeaderBackground => "header-background-swatches",
            Self::HeaderText => "header-text-swatches",
            Self::Divider => "header-divider-swatches",
            Self::SearchBackground => "search-background-swatches",
            Self::SearchText => "search-text-swatches",
            Self::TabArea => "tab-area-background-swatches",
            Self::Hover => "file-hover-color-swatches",
            Self::SidebarHover => "sidebar-hover-color-swatches",
        }
    }

    const fn invalid_id(self) -> &'static str {
        match self {
            Self::Hidden => "hidden-color-invalid",
            Self::HeaderBackground => "header-background-invalid",
            Self::HeaderText => "header-text-invalid",
            Self::Divider => "header-divider-invalid",
            Self::SearchBackground => "search-background-invalid",
            Self::SearchText => "search-text-invalid",
            Self::TabArea => "tab-area-background-invalid",
            Self::Hover => "file-hover-color-invalid",
            Self::SidebarHover => "sidebar-hover-color-invalid",
        }
    }

    /// Its name, for the radio group.
    fn title(self) -> Cow<'static, str> {
        match self {
            Self::Hidden => t!("settings.hidden_color"),
            Self::HeaderBackground => t!("settings.header_background"),
            Self::HeaderText => t!("settings.header_text"),
            Self::Divider => t!("settings.header_divider_color"),
            Self::SearchBackground => t!("settings.search_background"),
            Self::SearchText => t!("settings.search_text"),
            Self::TabArea => t!("settings.tab_area_background"),
            Self::Hover => t!("settings.file_hover_color"),
            Self::SidebarHover => t!("settings.sidebar_hover_color"),
        }
    }

    /// The theme's own color, in words.
    fn default_name(self) -> Cow<'static, str> {
        match self {
            Self::Hidden => t!("settings.hidden_color_default"),
            Self::HeaderBackground
            | Self::HeaderText
            | Self::SearchBackground
            | Self::SearchText
            | Self::TabArea
            | Self::Hover
            | Self::SidebarHover => {
                t!("settings.header_color_default")
            }
            Self::Divider => t!("settings.header_divider_auto"),
        }
    }

    /// The theme's own color on the "Default" swatch.
    fn default_fill(self) -> gpui::Rgba {
        let ink = |a: f32| theme::blend(theme::card(), theme::text(), a);
        match self {
            Self::Hidden => ink(theme::text_subtle().a),
            Self::HeaderBackground => gpui::Rgba {
                a: 1.,
                ..theme::surface()
            },
            Self::HeaderText => ink(theme::text_muted().a),
            Self::Divider => ink(theme::line_strong().a),
            Self::SearchBackground => ink(theme::wash().a),
            // Nothing is drawn there: the card shows through.
            Self::TabArea => ink(0.),
            Self::SearchText | Self::Hover | Self::SidebarHover => ink(theme::text().a),
        }
    }

    /// The color chosen in `s`, `None` for the theme's own.
    pub(super) const fn get(self, s: &Settings) -> Option<u32> {
        match self {
            Self::Hidden => s.hidden_file_color.color(),
            Self::HeaderBackground => s.detail_header_background.color(),
            Self::HeaderText => s.detail_header_foreground.color(),
            Self::Divider => s.detail_column_divider_color.color(),
            Self::SearchBackground => s.search_box_background.color(),
            Self::SearchText => s.search_box_foreground.color(),
            Self::TabArea => s.tab_area_background.color(),
            Self::Hover => s.file_hover_color.color(),
            Self::SidebarHover => s.sidebar_hover_color.color(),
        }
    }

    /// The accent is one of its colors (the hovers' only).
    const fn offers_accent(self) -> bool {
        matches!(self, Self::Hover | Self::SidebarHover)
    }

    /// The accent is chosen in `s`.
    pub(super) fn accent_chosen(self, s: &Settings) -> bool {
        match self {
            Self::Hover => s.file_hover_color == HoverColor::Accent,
            Self::SidebarHover => s.sidebar_hover_color == HoverColor::Accent,
            _ => false,
        }
    }

    /// Chooses the accent, where it is offered.
    fn put_accent(self, s: &mut Settings) {
        match self {
            Self::Hover => s.file_hover_color = HoverColor::Accent,
            Self::SidebarHover => s.sidebar_hover_color = HoverColor::Accent,
            _ => {}
        }
    }

    fn put(self, s: &mut Settings, color: Option<u32>) {
        match self {
            Self::Hidden => s.hidden_file_color = ColorChoice::of(color),
            Self::HeaderBackground => s.detail_header_background = ColorChoice::of(color),
            Self::HeaderText => s.detail_header_foreground = ColorChoice::of(color),
            Self::Divider => s.detail_column_divider_color = ColorChoice::of(color),
            Self::SearchBackground => s.search_box_background = ColorChoice::of(color),
            Self::SearchText => s.search_box_foreground = ColorChoice::of(color),
            Self::TabArea => s.tab_area_background = ColorChoice::of(color),
            Self::Hover => {
                s.file_hover_color = color.map_or(HoverColor::Default, HoverColor::Color);
            }
            Self::SidebarHover => {
                s.sidebar_hover_color = color.map_or(HoverColor::Default, HoverColor::Color);
            }
        }
    }
}

/// Whether `color` is one of the user's own rather than a swatch's: the strip and code are open
/// from the start then.
pub(super) fn custom(color: Option<u32>) -> bool {
    color.is_some_and(|c| !theme::ACCENT_PRESETS.iter().any(|&(_, preset)| preset == c))
}

/// The current choice in words: the theme's own, a swatch's name or the code.
pub(super) fn label(pick: Pick, color: Option<u32>) -> String {
    match color {
        None => pick.default_name().into_owned(),
        Some(c) => theme::ACCENT_PRESETS
            .iter()
            .find(|&&(_, preset)| preset == c)
            .map_or_else(
                || Accent::hex(c),
                |&(name, _)| accent_name(name).into_owned(),
            ),
    }
}

/// The choice in `s` in words: [`label`], or the accent's name when it is chosen.
pub(super) fn chosen_label(pick: Pick, s: &Settings) -> String {
    if pick.accent_chosen(s) {
        t!("settings.accent").into_owned()
    } else {
        label(pick, pick.get(s))
    }
}

/// What the code box shows for `color`: empty for the theme's own.
fn code(color: Option<u32>) -> String {
    color.map_or_default(Accent::hex)
}

/// The swatches and "Custom", with the hue strip and code under them while open.
pub(super) fn picker(pick: Pick, p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let (page, window) = (p.panel, p.window);
    let current = pick.get(p.s);
    let accent = pick.accent_chosen(p.s);
    let open = page.expanded.contains(pick.custom_id());
    let code_box = &page.codes[pick.ix()];
    div()
        .flex()
        .flex_col()
        .gap(theme::s_12())
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(theme::s_8())
                .child(swatches(
                    pick,
                    current,
                    accent,
                    &page.radios[2 + pick.ix()],
                    window,
                ))
                .child(custom_swatch(pick, open, custom(current), cx)),
        )
        .when(open, |d| {
            d.child(custom_editor(
                pick,
                &code_box.input,
                code_box.invalid,
                window,
                cx,
            ))
        })
        .into_any_element()
}

/// One swatch: the theme's own color, the accent (the hovers' only) or a preset.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tile {
    Theme,
    Accent,
    Preset(u32),
}

/// The theme's own color, the accent where offered, and each preset, as one radio group.
/// `accent`: the accent is the chosen one.
fn swatches(
    which: Pick,
    current: Option<u32>,
    accent: bool,
    focus: &gpui::FocusHandle,
    window: &Window,
) -> AnyElement {
    let held = held(focus, window);
    let mut options: Vec<(String, Tile, gpui::Background)> = vec![(
        which.default_name().into_owned(),
        Tile::Theme,
        which.default_fill().into(),
    )];
    if which.offers_accent() {
        options.push((
            t!("settings.accent").into_owned(),
            Tile::Accent,
            theme::signal().into(),
        ));
    }
    options.extend(theme::ACCENT_PRESETS.iter().map(|&(name, color)| {
        (
            accent_name(name).into_owned(),
            Tile::Preset(color),
            theme::hidden_text_preview(color).into(),
        )
    }));
    let mut picks = Vec::new();
    let mut at = None;
    let tiles = options
        .into_iter()
        .enumerate()
        .map(|(ix, (name, tile, fill))| {
            let selected = match tile {
                Tile::Theme => current.is_none() && !accent,
                Tile::Accent => accent,
                Tile::Preset(color) => current == Some(color),
            };
            if selected {
                at = Some(ix);
            }
            let picked = pick(
                move |s| match tile {
                    Tile::Theme => which.put(s, None),
                    Tile::Accent => which.put_accent(s),
                    Tile::Preset(color) => which.put(s, Some(color)),
                },
                held,
                selected,
            );
            picks.push(Rc::clone(&picked.0));
            swatch((which.id(), ix), name, selected, fill, &picked)
        })
        .collect();
    radio_group(which.swatches_id(), which.title(), focus, picks, at, tiles).into_any_element()
}

/// "Custom": opens and closes the hue strip and code; ringed while the color is the user's own.
fn custom_swatch(
    pick: Pick,
    open: bool,
    picked: bool,
    cx: &mut Context<SettingsPanel>,
) -> AnyElement {
    let label = t!("settings.custom").into_owned();
    let hues = gpui::linear_gradient(
        135.,
        gpui::linear_color_stop(theme::hidden_text_preview(theme::accent_from_hue(30.)), 0.),
        gpui::linear_color_stop(theme::hidden_text_preview(theme::accent_from_hue(270.)), 1.),
    );
    let id = pick.custom_id();
    let dot = div()
        .id(id)
        .debug_selector(move || id.to_owned())
        .a11y(gpui::Role::Button, label.clone())
        .a11y_open_close(open, cx.entity().downgrade(), move |this, _, cx| {
            this.toggle_card(id, cx);
        })
        .key_stop()
        .size(swatch_size())
        .flex_none()
        .rounded(theme::R_FULL)
        .border_1()
        .border_color(theme::line_strong())
        .bg(hues)
        .cursor_pointer()
        .tooltip(crate::workspace::tooltip(label))
        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.toggle_card(id, cx)));
    swatch_ring(picked, dot.into_any_element()).into_any_element()
}

/// The hue strip and the `#RRGGBB` code, with how to write one after an unreadable code.
fn custom_editor(
    pick: Pick,
    input: &Entity<TextInput>,
    invalid: bool,
    window: &Window,
    cx: &Context<SettingsPanel>,
) -> AnyElement {
    let code_id = pick.id();
    let code = crate::components::field(input, window, cx)
        .debug_selector(move || format!("{code_id}-code"))
        .w(theme::scaled_px(96.))
        .h(theme::h_ctl_sm())
        .text_size(theme::fs_12());
    let invalid_id = pick.invalid_id();
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(theme::s_12())
        .child(
            div()
                .text_size(theme::fs_12())
                .text_color(theme::text_muted())
                .child(t!("settings.custom").into_owned()),
        )
        .child(hue_strip(pick))
        .child(code)
        .when(invalid, |d| {
            d.child(
                div()
                    .id(invalid_id)
                    .debug_selector(move || invalid_id.to_owned())
                    .a11y_live(
                        gpui::Role::Alert,
                        t!("settings.hidden_color_invalid").into_owned(),
                    )
                    .text_size(theme::fs_12())
                    .text_color(theme::danger())
                    .child(t!("settings.hidden_color_invalid").into_owned()),
            )
        })
        .into_any_element()
}

/// Hue strip: 36 cells of the colors they set, click to pick one.
fn hue_strip(pick: Pick) -> impl IntoElement {
    div()
        .flex()
        .rounded(theme::R_FULL)
        .overflow_hidden()
        .children((0..HUE_STEPS).map(move |ix| {
            let color = theme::accent_from_hue(ix as f32 * HUE_STEP);
            div()
                .id((pick.hue_id(), ix))
                .w(theme::scaled_px(8.))
                .h(theme::scaled_px(16.))
                .bg(theme::hidden_text_preview(color))
                .cursor_pointer()
                .on_click(move |_, _, cx| set(cx, |s| pick.put(s, Some(color))))
        }))
}

/// A color's code box, and whether Enter was pressed on a code that can't be read (the box then
/// says how to write one).
pub(super) struct CodeBox {
    pub(super) input: Entity<TextInput>,
    pub(super) invalid: bool,
}

impl SettingsPanel {
    /// The code boxes when the page opens, each with its color's code: a whole six-digit code
    /// applies as it is typed or pasted, a three-digit one on Enter; leaving a box drops what was
    /// typed and not applied.
    pub(super) fn new_code_boxes(
        settings: &Settings,
        subscriptions: &mut Vec<gpui::Subscription>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> [CodeBox; Pick::ALL.len()] {
        Pick::ALL.map(|pick| {
            let input = cx.new(|cx| {
                let mut input = TextInput::new("#RRGGBB", cx).key_stop();
                input.set_text(code(pick.get(settings)), cx);
                input
            });
            subscriptions.push(cx.subscribe_in(
                &input,
                window,
                move |this, input, event, window, cx| {
                    this.on_code_input(pick, input, event, window, cx);
                },
            ));
            // Blur is told during a draw, where a change schedules no frame: the box is put back
            // after it.
            subscriptions.push(cx.on_blur(
                &input.focus_handle(cx),
                window,
                move |_, window, cx| {
                    cx.defer_in(window, move |this, window, cx| {
                        this.sync_code_box(pick, window, cx);
                    });
                },
            ));
            CodeBox {
                input,
                invalid: false,
            }
        })
    }

    /// Enter on a code that can't be read says how to write one; Esc puts back the chosen
    /// color's code, as leaving the box does.
    fn on_code_input(
        &mut self,
        pick: Pick,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).committed_text();
        let typed = text.trim().trim_start_matches('#');
        match event {
            InputEvent::Changed => {
                if std::mem::take(&mut self.codes[pick.ix()].invalid) {
                    cx.notify();
                }
                if typed.len() == 6
                    && let Some(color) = Accent::parse_hex(&text)
                {
                    set_color(pick, color, cx);
                }
            }
            InputEvent::Confirm => {
                if typed.is_empty() {
                    // An empty box isn't a reset: the chosen color stays.
                    self.leave_code_box(pick, window, cx);
                } else if let Some(color) = Accent::parse_hex(&text) {
                    set_color(pick, color, cx);
                    self.leave_code_box(pick, window, cx);
                } else {
                    self.codes[pick.ix()].invalid = true;
                    cx.notify();
                }
            }
            InputEvent::Cancel => self.leave_code_box(pick, window, cx),
        }
    }

    fn leave_code_box(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        self.codes[pick.ix()].invalid = false;
        window.focus(&self.focus, cx);
        self.sync_code_box(pick, window, cx);
        cx.notify();
    }

    /// Keeps the code boxes on the chosen colors when they change elsewhere (swatches, hue strip,
    /// reset, another window).
    pub(super) fn sync_code_boxes(&mut self, window: &Window, cx: &mut Context<Self>) {
        for pick in Pick::ALL {
            self.sync_code_box(pick, window, cx);
        }
    }

    /// Puts `pick`'s chosen code back in its box, dropping what was typed and not applied. Left
    /// alone while focused.
    fn sync_code_box(&mut self, pick: Pick, window: &Window, cx: &mut Context<Self>) {
        let input = self.codes[pick.ix()].input.clone();
        if input.focus_handle(cx).is_focused(window) {
            return;
        }
        if std::mem::take(&mut self.codes[pick.ix()].invalid) {
            cx.notify();
        }
        let text = code(pick.get(&SettingsStore::global(cx).read(cx).settings));
        let replaced = input.update(cx, |input, cx| {
            let differs = input.text() != text;
            if differs {
                input.set_text(text, cx);
            }
            differs
        });
        // The box is drawn by this page, which redraws for it.
        if replaced {
            cx.notify();
        }
    }
}

fn set_color(pick: Pick, color: u32, cx: &mut gpui::App) {
    set(cx, |s| {
        if pick.get(s) != Some(color) {
            pick.put(s, Some(color));
        }
    });
}
