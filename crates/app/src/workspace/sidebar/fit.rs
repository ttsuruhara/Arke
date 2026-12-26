// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! Sharing the full sidebar's height between the places' lists and the vertical tab list
//! (`docs/fork/vertical-tabs-height.md`): as tabs are opened, the list below the tabs gives way
//! first, then the one above them, both down to two rows and never into the favorites' room, and
//! only then does the tab list scroll. The order is told to the layout with flex shrink factors far
//! apart; how far each list may give way comes from last frame's heights, which a recorder drawn
//! in each list notes.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{AnyElement, Bounds, Pixels, ScrollHandle, canvas, prelude::*, px};

use super::{SectionRuns, Sidebar};
use crate::theme;
use crate::workspace::Workspace;

/// Flex shrink factors once last frame's heights are known: the list below the tabs gives way
/// first, then the list above them, then the tab list (1). Far apart, so each is down to its
/// least before the next one moves (and grows back last).
const BELOW_GIVES_WAY: f32 = 1e10;
const ABOVE_GIVES_WAY: f32 = 1e5;

/// How readily the list above the tabs, the tab list and the list below them give way.
#[derive(Clone, Copy)]
pub(super) struct Shrink {
    pub(super) above: f32,
    pub(super) tabs: f32,
    pub(super) below: f32,
}

impl Shrink {
    /// Shared out from last frame's heights (`fitted`), or, until they are known, as before: the
    /// tab list and the list below it first, the list above last.
    pub(super) const fn of(fitted: bool) -> Self {
        if fitted {
            Self {
                above: ABOVE_GIVES_WAY,
                tabs: 1.,
                below: BELOW_GIVES_WAY,
            }
        } else {
            Self {
                above: 1.,
                tabs: super::TABS_GIVE_WAY,
                below: super::TABS_GIVE_WAY,
            }
        }
    }
}

/// How far apart two heights are before they count as a change worth drawing again for.
const SETTLED: Pixels = px(0.5);

/// One scrolling list as it was drawn last frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct ListShape {
    /// The list's frame.
    pub(super) frame: Pixels,
    /// Everything in it, scrolled or not.
    pub(super) content: Pixels,
    /// Where the favorites (and the Shelf) end, from the top of the content, when they are in it.
    pub(super) favorites: Option<Pixels>,
}

impl ListShape {
    fn near(self, other: Self) -> bool {
        let close = |a: Pixels, b: Pixels| (a - b).abs() < SETTLED;
        close(self.frame, other.frame)
            && close(self.content, other.content)
            && match (self.favorites, other.favorites) {
                (Some(a), Some(b)) => close(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

/// Last frame's shapes of the list above the tabs, the tab list and the list below them, and
/// where the sidebar's column and the room left over at its end were drawn, written by the
/// recorders drawn in them.
#[derive(Default)]
pub(in crate::workspace) struct Fit {
    pub(super) above: Rc<Cell<Option<ListShape>>>,
    pub(super) tabs: Rc<Cell<Option<ListShape>>>,
    pub(super) below: Rc<Cell<Option<ListShape>>>,
    pub(super) column: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The room under the last tab, which takes what is left over with no list below the tabs.
    pub(super) list_end: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The room under the list below the tabs, which takes what is left over then.
    pub(super) space: Rc<Cell<Option<Bounds<Pixels>>>>,
    /// The bottom row (Settings, the workspaces, the Shelf, the Recycle Bin), the last thing in
    /// the column.
    pub(super) foot: Rc<Cell<Option<Bounds<Pixels>>>>,
}

/// The least height each places' list is given this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Floors {
    pub(super) above: Pixels,
    pub(super) below: Pixels,
}

/// The height the lists and the tab list share, from last frame: what they took, plus the room
/// left over in the space after the tabs or the lists below them (`spare` tall, which keeps at
/// least `spare_least`), less what the last thing in the column (its bottom row, ending at `end`)
/// ran past the `column`'s end.
pub(super) fn shared(
    frames: Pixels,
    spare: Pixels,
    spare_least: Pixels,
    end: Pixels,
    column: Pixels,
) -> Pixels {
    let left = (spare - spare_least).max(px(0.));
    let past = (end - column).max(px(0.));
    (frames + left - past).max(px(0.))
}

/// How tall the lists above and below the tabs (`None` when not drawn) are kept at least, when
/// they and the tab list share `shared`.
///
/// Each list keeps two rows, or all of it when shorter. The one with the favorites keeps them too,
/// down to their last row (all of it when they end the list), within the manual `split` for the
/// list above; but not into the tabs' three rows (`tabs_least`), which come first.
pub(super) fn floors(
    (above, below): (Option<ListShape>, Option<ListShape>),
    shared: Pixels,
    tabs_least: Pixels,
    split: Option<Pixels>,
    row: Pixels,
) -> Floors {
    let two_rows = row * 2.;
    let least = |list: Option<ListShape>| list.map_or(px(0.), |l| l.content.min(two_rows));
    let floor = |list: Option<ListShape>, cap: Option<Pixels>, other: Pixels| {
        let Some(shape) = list else {
            return px(0.);
        };
        let whole = cap.map_or(shape.content, |cap| shape.content.min(cap));
        let favorites = shape.favorites.map_or(px(0.), |end| end.min(whole));
        let room = (shared - tabs_least - other).max(px(0.));
        least(list).max(favorites.min(room))
    };
    Floors {
        above: floor(above, split, least(below)),
        below: floor(below, None, least(above)),
    }
}

/// A zero-size element that notes how `scroll`'s list was drawn in its frame (the parent, which
/// must be `relative`), with where the favorites end when `favorites` are its items. A change asks
/// for another frame, so the heights shared out follow it at once.
pub(super) fn recorder(
    slot: &Rc<Cell<Option<ListShape>>>,
    scroll: &ScrollHandle,
    favorites: Option<Range<usize>>,
) -> AnyElement {
    let slot = Rc::clone(slot);
    let scroll = scroll.clone();
    canvas(
        move |bounds, window, _| {
            let list = scroll.bounds();
            let favorites = favorites
                .filter(|range| !range.is_empty())
                .and_then(|range| scroll.bounds_for_item(range.end - 1))
                .map(|item| item.bottom() - list.top());
            let shape = ListShape {
                frame: bounds.size.height,
                content: list.size.height + scroll.max_offset().y,
                favorites,
            };
            if slot.get().is_none_or(|old| !old.near(shape)) {
                slot.set(Some(shape));
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// A zero-size element that notes where its parent (which must be `relative`) was drawn; a change
/// asks for another frame, as [`recorder`] does.
pub(super) fn bounds_recorder(slot: &Rc<Cell<Option<Bounds<Pixels>>>>) -> AnyElement {
    let slot = Rc::clone(slot);
    canvas(
        move |bounds, window, _| {
            let moved = slot.get().is_none_or(|old| {
                (old.top() - bounds.top()).abs() >= SETTLED
                    || (old.size.height - bounds.size.height).abs() >= SETTLED
            });
            if moved {
                slot.set(Some(bounds));
                window.request_animation_frame();
            }
        },
        |_, (), _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

impl Sidebar {
    /// The least heights of the places' lists this frame ([`floors`]), from last frame's. A list
    /// not drawn now forgets its height, so it isn't taken for one drawn later. The tabs `folded`
    /// to their heading take no height and are kept none.
    pub(super) fn fit_floors(
        &self,
        horizontal: bool,
        folded: bool,
        runs: &SectionRuns,
        split: Option<Pixels>,
    ) -> Option<Floors> {
        let fit = &self.fit;
        if horizontal {
            for slot in [&fit.above, &fit.tabs, &fit.below] {
                slot.set(None);
            }
            for slot in [&fit.column, &fit.list_end, &fit.space, &fit.foot] {
                slot.set(None);
            }
            return None;
        }
        if folded {
            fit.tabs.set(Some(ListShape::default()));
        }
        if !runs.above_drawn {
            fit.above.set(None);
        }
        // The room left over is under the last tab, or under the list below the tabs.
        let (spare, spare_least) = if runs.below_drawn {
            fit.list_end.set(None);
            (&fit.space, px(0.))
        } else {
            fit.below.set(None);
            fit.space.set(None);
            (&fit.list_end, if folded { px(0.) } else { theme::s_32() })
        };
        let drawn = |slot: &std::cell::Cell<Option<ListShape>>, on: bool| {
            if on { slot.get().map(Some) } else { Some(None) }
        };
        let above = drawn(&fit.above, runs.above_drawn)?;
        let below = drawn(&fit.below, runs.below_drawn)?;
        let frames = [above, fit.tabs.get(), below]
            .into_iter()
            .flatten()
            .fold(px(0.), |sum, shape| sum + shape.frame);
        let shared = shared(
            frames,
            spare.get()?.size.height,
            spare_least,
            fit.foot.get()?.bottom(),
            fit.column.get()?.bottom(),
        );
        // The tab list drawn last frame too, so its height is in `frames`.
        fit.tabs.get()?;
        // With the tabs first in the sidebar and the line under them not dragged, they keep room
        // for a few more (#1866), which the list below leaves them too.
        let tab_count = self.props.tabs.rows.len();
        let tabs_least = if folded {
            px(0.)
        } else if !runs.above_drawn && runs.below_drawn && split.is_none() {
            Workspace::tab_lead_min_height(tab_count)
        } else {
            Workspace::tab_list_min_height(tab_count)
        };
        Some(floors(
            (above, below),
            shared,
            tabs_least,
            split,
            theme::h_row_side(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROW: Pixels = px(32.);

    fn shape(frame: f32, content: f32, favorites: Option<f32>) -> ListShape {
        ListShape {
            frame: px(frame),
            content: px(content),
            favorites: favorites.map(px),
        }
    }

    #[test]
    fn the_room_left_over_is_shared_and_what_ran_past_the_end_is_not() {
        // 100 left over past its least 32.
        assert_eq!(
            shared(px(600.), px(132.), px(32.), px(932.), px(932.)),
            px(700.)
        );
        // Squeezed to its least and 50 past the end: the lists took more than there was.
        assert_eq!(
            shared(px(600.), px(32.), px(32.), px(832.), px(782.)),
            px(550.)
        );
    }

    #[test]
    fn the_favorites_keep_their_room_and_the_drives_under_them_give_way() {
        let floors = floors(
            (Some(shape(500., 500., Some(200.))), None),
            px(800.),
            px(100.),
            None,
            ROW,
        );
        assert_eq!(floors.above, px(200.));
        assert_eq!(floors.below, px(0.));
    }

    #[test]
    fn favorites_ending_the_list_keep_all_of_it_within_the_dragged_height() {
        let floors = floors(
            (Some(shape(300., 500., Some(500.))), None),
            px(800.),
            px(100.),
            Some(px(300.)),
            ROW,
        );
        assert_eq!(floors.above, px(300.));
    }

    #[test]
    fn without_favorites_a_list_keeps_two_rows_or_all_of_a_shorter_one() {
        let floors = floors(
            (Some(shape(500., 500., None)), Some(shape(20., 20., None))),
            px(800.),
            px(100.),
            None,
            ROW,
        );
        assert_eq!(floors.above, ROW * 2.);
        assert_eq!(floors.below, px(20.));
    }

    #[test]
    fn the_tabs_three_rows_come_before_the_favorites_in_a_short_window() {
        // 300 shared: the tabs keep 100 and the list below 64, so the favorites get 136 of 250.
        let floors = floors(
            (
                Some(shape(136., 400., Some(250.))),
                Some(shape(64., 200., None)),
            ),
            px(300.),
            px(100.),
            None,
            ROW,
        );
        assert_eq!(floors.above, px(136.));
        assert_eq!(floors.below, ROW * 2.);
    }
}
