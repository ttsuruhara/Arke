//! Settings › Appearance › the name color of hidden items (fork: `docs/fork/hidden-file-color.md`):
//! "Default" and the accent's preset colors as one radio group, then "Custom", which opens a hue
//! strip and a `#RRGGBB` code of its own; a sample of a normal and a hidden name on the list's
//! background under them, with a warning when the chosen color is faint on it.

use std::borrow::Cow;
use std::rc::Rc;

use gpui::{AnyElement, ClickEvent, Context, Entity, Focusable as _, Window, div, prelude::*, svg};
use rust_i18n::t;

use super::appearance::{accent_name, held};
use super::rows::{row_over, set};
use super::tiles::{pick, radio_group, swatch, swatch_ring, swatch_size};
use super::{Page, SettingsPanel};
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::keynav::KeyStop as _;
use crate::settings::{Accent, HiddenColor, SettingsStore};
use crate::text_input::{InputEvent, TextInput};
use crate::theme;

/// The hue strip and code are open (in `SettingsPanel::expanded`).
pub(super) const CUSTOM: &str = "hidden-color-custom";

/// Hue strip step in degrees and number of steps (as the accent's).
const HUE_STEP: f32 = 10.;
const HUE_STEPS: usize = 36;

/// Whether `color` is one of the user's own rather than a swatch's: the strip and code are open
/// from the start then.
pub(super) fn custom(color: HiddenColor) -> bool {
    matches!(
        color,
        HiddenColor::Color(c) if !theme::ACCENT_PRESETS.iter().any(|&(_, preset)| preset == c)
    )
}

/// The current choice in words: "Default", a swatch's name or the code.
pub(super) fn label(color: HiddenColor) -> String {
    match color {
        HiddenColor::Default => t!("settings.hidden_color_default").into_owned(),
        HiddenColor::Color(c) => theme::ACCENT_PRESETS
            .iter()
            .find(|&&(_, preset)| preset == c)
            .map_or_else(
                || Accent::hex(c),
                |&(name, _)| accent_name(name).into_owned(),
            ),
    }
}

/// What the code box shows for `color`: empty for the default.
fn code(color: HiddenColor) -> String {
    color.color().map_or_default(Accent::hex)
}

pub(super) fn hidden_color(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    row_over(
        Icon::EyeOff,
        t!("settings.hidden_color"),
        Some(t!("settings.hidden_color_desc")),
        Some(label(p.s.hidden_file_color)),
        body(p, cx),
    )
}

fn body(p: &Page<'_>, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let (page, window) = (p.panel, p.window);
    let current = p.s.hidden_file_color;
    let open = page.expanded.contains(CUSTOM);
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
                .child(swatches(current, &page.radios[2], window))
                .child(custom_swatch(open, custom(current), cx)),
        )
        .when(open, |d| {
            d.child(custom_editor(
                &page.hidden_input,
                page.hidden_invalid,
                window,
                cx,
            ))
        })
        .child(sample())
        .children(
            current
                .color()
                .filter(|&c| !theme::hidden_text_readable(c))
                .map(|_| warning()),
        )
        .into_any_element()
}

/// "Default" (the theme's subtle text) and each preset, as one radio group.
fn swatches(current: HiddenColor, focus: &gpui::FocusHandle, window: &Window) -> AnyElement {
    let held = held(focus, window);
    let mut options: Vec<(String, HiddenColor, gpui::Background)> = vec![(
        t!("settings.hidden_color_default").into_owned(),
        HiddenColor::Default,
        theme::blend(theme::card(), theme::text(), theme::text_subtle().a).into(),
    )];
    options.extend(theme::ACCENT_PRESETS.iter().map(|&(name, color)| {
        (
            accent_name(name).into_owned(),
            HiddenColor::Color(color),
            theme::hidden_text_preview(color).into(),
        )
    }));
    let mut picks = Vec::new();
    let mut at = None;
    let tiles = options
        .into_iter()
        .enumerate()
        .map(|(ix, (name, color, fill))| {
            let selected = current == color;
            if selected {
                at = Some(ix);
            }
            let pick = pick(move |s| s.hidden_file_color = color, held, selected);
            picks.push(Rc::clone(&pick.0));
            swatch(("hidden-color", ix), name, selected, fill, &pick)
        })
        .collect();
    radio_group(
        "hidden-color-swatches",
        t!("settings.hidden_color"),
        focus,
        picks,
        at,
        tiles,
    )
    .into_any_element()
}

/// "Custom": opens and closes the hue strip and code; ringed while the color is the user's own.
fn custom_swatch(open: bool, picked: bool, cx: &mut Context<SettingsPanel>) -> AnyElement {
    let label = t!("settings.custom").into_owned();
    let hues = gpui::linear_gradient(
        135.,
        gpui::linear_color_stop(theme::hidden_text_preview(theme::accent_from_hue(30.)), 0.),
        gpui::linear_color_stop(theme::hidden_text_preview(theme::accent_from_hue(270.)), 1.),
    );
    let dot = div()
        .id(CUSTOM)
        .debug_selector(|| CUSTOM.to_owned())
        .a11y(gpui::Role::Button, label.clone())
        .a11y_open_close(open, cx.entity().downgrade(), |this, _, cx| {
            this.toggle_card(CUSTOM, cx);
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
        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.toggle_card(CUSTOM, cx)));
    swatch_ring(picked, dot.into_any_element()).into_any_element()
}

/// The hue strip and the `#RRGGBB` code, with how to write one after an unreadable code.
fn custom_editor(
    input: &Entity<TextInput>,
    invalid: bool,
    window: &Window,
    cx: &Context<SettingsPanel>,
) -> AnyElement {
    let code = crate::components::field(input, window, cx)
        .debug_selector(|| "hidden-color-code".to_owned())
        .w(theme::scaled_px(96.))
        .h(theme::h_ctl_sm())
        .text_size(theme::fs_12());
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
        .child(hue_strip())
        .child(code)
        .when(invalid, |d| {
            d.child(
                div()
                    .id("hidden-color-invalid")
                    .debug_selector(|| "hidden-color-invalid".to_owned())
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
fn hue_strip() -> impl IntoElement {
    div()
        .flex()
        .rounded(theme::R_FULL)
        .overflow_hidden()
        .children((0..HUE_STEPS).map(|ix| {
            let color = theme::accent_from_hue(ix as f32 * HUE_STEP);
            div()
                .id(("hidden-color-hue", ix))
                .w(theme::scaled_px(8.))
                .h(theme::scaled_px(16.))
                .bg(theme::hidden_text_preview(color))
                .cursor_pointer()
                .on_click(move |_, _, cx| {
                    set(cx, |s| s.hidden_file_color = HiddenColor::Color(color));
                })
        }))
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

/// The chosen color is faint on the list: said, not prevented.
fn warning() -> AnyElement {
    div()
        .debug_selector(|| "hidden-color-faint".to_owned())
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
        .child(t!("settings.hidden_color_faint").into_owned())
        .into_any_element()
}

impl SettingsPanel {
    /// The code box: a whole six-digit code applies as it is typed or pasted, a three-digit one
    /// on Enter. Enter on a code that can't be read says how to write one; Esc puts back the
    /// chosen color's code, as leaving the box does (`sync_hidden_input`, on blur).
    pub(super) fn on_hidden_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = input.read(cx).committed_text();
        let typed = text.trim().trim_start_matches('#');
        match event {
            InputEvent::Changed => {
                if self.hidden_invalid {
                    self.hidden_invalid = false;
                    cx.notify();
                }
                if typed.len() == 6
                    && let Some(color) = Accent::parse_hex(&text)
                {
                    set_hidden(color, cx);
                }
            }
            InputEvent::Confirm => {
                if typed.is_empty() {
                    // An empty box isn't a reset: the chosen color stays.
                    self.leave_hidden_input(window, cx);
                } else if let Some(color) = Accent::parse_hex(&text) {
                    set_hidden(color, cx);
                    self.leave_hidden_input(window, cx);
                } else {
                    self.hidden_invalid = true;
                    cx.notify();
                }
            }
            InputEvent::Cancel => self.leave_hidden_input(window, cx),
        }
    }

    fn leave_hidden_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.hidden_invalid = false;
        window.focus(&self.focus, cx);
        self.sync_hidden_input(window, cx);
        cx.notify();
    }

    /// Keeps the code box on the chosen color when it changes elsewhere (swatches, hue strip,
    /// reset, another window) and when the box is left, dropping what was typed and not applied.
    /// Left alone while focused.
    pub(super) fn sync_hidden_input(&mut self, window: &Window, cx: &mut Context<Self>) {
        let input = self.hidden_input.clone();
        if input.focus_handle(cx).is_focused(window) {
            return;
        }
        if self.hidden_invalid {
            self.hidden_invalid = false;
            cx.notify();
        }
        let text = code(
            SettingsStore::global(cx)
                .read(cx)
                .settings
                .hidden_file_color,
        );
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

    /// The code box when it is created: the chosen color's code.
    pub(super) fn new_hidden_input(
        color: HiddenColor,
        cx: &mut Context<Self>,
    ) -> Entity<TextInput> {
        cx.new(|cx| {
            let mut input = TextInput::new("#RRGGBB", cx).key_stop();
            input.set_text(code(color), cx);
            input
        })
    }
}

fn set_hidden(color: u32, cx: &mut gpui::App) {
    set(cx, |s| {
        if s.hidden_file_color.color() != Some(color) {
            s.hidden_file_color = HiddenColor::Color(color);
        }
    });
}
