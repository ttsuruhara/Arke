//! GPUI tests for the Details header and columns (`explorer/details.rs`): multi-key sorting,
//! reordering, resizing and fitting, the column menu, and the Link target column.

use gpui::{Modifiers, MouseButton, Pixels, point, px};

use super::*;
use crate::folder_views::FolderViewStore;
use crate::prefs::Col;
use crate::settings::SettingsStore;

fn change_settings(cx: &mut VisualTestContext, f: impl FnOnce(&mut crate::settings::Settings)) {
    cx.update(|_, cx| {
        SettingsStore::global(cx).update(cx, |s, cx| s.update(f, cx));
        // The workspace applies list prefs on settings changes; these tests have no workspace.
        crate::prefs::apply(&SettingsStore::global(cx).read(cx).settings.clone(), cx);
    });
    cx.run_until_parked();
}

fn apply_prefs(cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        crate::prefs::apply(&SettingsStore::global(cx).read(cx).settings.clone(), cx);
    });
    cx.run_until_parked();
}

/// Middle of a column's header. Columns run left to right from Name, each its own width.
fn header_x(view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col) -> (Pixels, Pixels) {
    let columns = view.update(cx, |v, _| v.header_columns_for_test());
    let bounds = view.update(cx, |v, _| v.list_bounds_for_test());
    let y = bounds.top() - crate::theme::h_header() / 2.;
    columns.iter().find(|(c, _, _)| *c == col).map_or_else(
        || panic!("{col:?} not in the header: {columns:?}"),
        |&(_, left, width)| (left + width / 2., y),
    )
}

/// Where `col`'s divider is: half a gap past its right edge.
fn divider_x(view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col) -> (Pixels, Pixels) {
    let columns = view.update(cx, |v, _| v.header_columns_for_test());
    let bounds = view.update(cx, |v, _| v.list_bounds_for_test());
    let y = bounds.top() - crate::theme::h_header() / 2.;
    columns.iter().find(|(c, _, _)| *c == col).map_or_else(
        || panic!("{col:?} not in the header: {columns:?}"),
        |&(_, left, width)| (left + width + crate::theme::s_12() / 2., y),
    )
}

fn click_header(
    view: &Entity<Explorer>,
    cx: &mut VisualTestContext,
    col: Col,
    modifiers: Modifiers,
) {
    let (x, y) = header_x(view, cx, col);
    cx.simulate_click(point(x, y), modifiers);
    cx.run_until_parked();
}

/// Where `col` is among the sort keys (0 is the primary) and its direction, as its header shows
/// them with its arrow and number.
fn key(view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col) -> Option<(usize, bool)> {
    let column = col.sort_column()?;
    view.update(cx, |v, _| v.sort.key_of(column))
}

/// The Details header as a screen reader reads it: its column headers' names, left to right.
pub(super) fn header_read(cx: &mut VisualTestContext) -> Vec<String> {
    screen::connect(cx);
    screen::Screen::read(cx)
        .in_order()
        .into_iter()
        .filter(|n| n.role() == "ColumnHeader")
        .map(|n| n.label().to_owned())
        .collect()
}

/// The names `cols`' headers have.
pub(super) fn header_names(cols: &[Col]) -> Vec<String> {
    cols.iter().map(|c| c.label().into_owned()).collect()
}

/// Plain click sorts by one column; Shift+click adds the next key (and flips it when clicked
/// again); a plain click goes back to one key. The keys are remembered for the folder.
#[gpui::test]
fn shift_click_adds_sort_keys(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(
        r"C:\m",
        vec![
            file("a.txt", 5),
            file("b.txt", 9),
            file("c.jpg", 5),
            file("d.jpg", 9),
        ],
    );
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\m");
    wait_until(cx, &view, "load", loaded(r"C:\m"));
    apply_prefs(cx);

    click_header(&view, cx, Col::Type, Modifiers::none());
    wait_until(cx, &view, "by type", |v| {
        names(v) == ["c.jpg", "d.jpg", "a.txt", "b.txt"]
    });
    click_header(&view, cx, Col::Size, Modifiers::shift());
    wait_until(cx, &view, "type, then largest first", |v| {
        names(v) == ["d.jpg", "c.jpg", "b.txt", "a.txt"]
    });
    assert_eq!(key(&view, cx, Col::Type), Some((0, true)));
    assert_eq!(key(&view, cx, Col::Size), Some((1, false)));
    let remembered = cx.update(|_, cx| {
        FolderViewStore::global(cx)
            .read(cx)
            .peek(Path::new(r"C:\m"))
    });
    assert_eq!(
        remembered.and_then(|v| v.then[0]).map(|k| k.column),
        Some(SortColumn::Size),
        "the second key is remembered for the folder"
    );

    click_header(&view, cx, Col::Size, Modifiers::shift());
    wait_until(cx, &view, "type, then smallest first", |v| {
        names(v) == ["c.jpg", "d.jpg", "a.txt", "b.txt"]
    });
    click_header(&view, cx, Col::Size, Modifiers::none());
    wait_until(cx, &view, "size alone", |v| {
        names(v) == ["d.jpg", "b.txt", "c.jpg", "a.txt"]
    });
    assert_eq!(key(&view, cx, Col::Type), None);
    assert_eq!(view.update(cx, |v, _| v.sort.key_count()), 1);
}

/// Dragging a header onto another moves it there, saved in settings (with "Remember view for
/// each folder" off; on: `columns_shown_and_their_order_are_remembered_per_folder`).
#[gpui::test]
fn dragging_a_header_reorders_columns(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\r", vec![file("a.txt", 1)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\r");
    wait_until(cx, &view, "load", loaded(r"C:\r"));
    change_settings(cx, |st| st.remember_folder_views = false);
    assert_eq!(
        header_read(cx),
        header_names(&[Col::Name, Col::Modified, Col::Type, Col::Size])
    );
    let from = header_x(&view, cx, Col::Size);
    let to = header_x(&view, cx, Col::Modified);
    cx.simulate_mouse_down(point(from.0, from.1), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        point(from.0 - px(20.), from.1),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(point(to.0, to.1), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(to.0, to.1), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    apply_prefs(cx);
    assert_eq!(
        header_read(cx),
        header_names(&[Col::Name, Col::Size, Col::Modified, Col::Type])
    );
    let order = cx.update(|_, cx| {
        SettingsStore::global(cx)
            .read(cx)
            .settings
            .column_order
            .clone()
    });
    assert_eq!(order.first().map(String::as_str), Some("size"), "{order:?}");
    assert_eq!(
        view.update(cx, |v, _| v.sort.column),
        SortColumn::Name,
        "a drag is not a click"
    );
}

/// The header's right-click menu lists every optional column, checked when shown, and switches
/// the same settings as the Settings page (with "Remember view for each folder" off; on:
/// `columns_shown_and_their_order_are_remembered_per_folder`).
#[gpui::test]
fn header_menu_toggles_columns(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(
        r"C:\h",
        vec![Entry::new("a.TXT", EntryKind::File, 1, None, 0x21)],
    );
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\h");
    wait_until(cx, &view, "load", loaded(r"C:\h"));
    change_settings(cx, |st| st.remember_folder_views = false);
    cx.update(|window, cx| {
        view.update(cx, |v, cx| {
            v.open_header_menu(point(px(300.), px(60.)), window, cx);
        });
    });
    let checked = view.update(cx, |v, _| {
        v.context_menu
            .open
            .as_ref()
            .map(crate::explorer::ContextMenuForTest::checked_labels)
    });
    assert_eq!(
        checked,
        Some(vec![
            t!("col.modified").into_owned(),
            t!("col.type").into_owned(),
            t!("col.size").into_owned(),
        ])
    );
    let labels = menu_labels(&view, cx).unwrap();
    assert!(
        labels.contains(&t!("col.link_target").into_owned()),
        "{labels:?}"
    );
    run_command(&view, cx, MenuCommand::ToggleColumn(Col::Attributes));
    apply_prefs(cx);
    assert!(cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.show_attributes));
    change_settings(cx, |st| st.show_extension = true);
    assert_eq!(
        header_read(cx),
        header_names(&[
            Col::Name,
            Col::Modified,
            Col::Type,
            Col::Extension,
            Col::Attributes,
            Col::Size
        ])
    );
    // Attributes sort by their letters.
    click_header(&view, cx, Col::Attributes, Modifiers::none());
    assert_eq!(
        view.update(cx, |v, _| v.sort.column),
        SortColumn::Attributes
    );
}

/// Drags `col`'s divider (on its right edge) by `dx`.
fn drag_divider(view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col, dx: Pixels) {
    let (x, y) = divider_x(view, cx, col);
    cx.simulate_mouse_down(point(x, y), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(x + dx / 2., y), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(point(x + dx, y), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(x + dx, y), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn columns(view: &Entity<Explorer>, cx: &mut VisualTestContext) -> Vec<(Col, Pixels, Pixels)> {
    view.update(cx, |v, _| v.header_columns_for_test())
}

fn saved_width(cx: &mut VisualTestContext, col: Col) -> Option<u16> {
    cx.update(|_, cx| {
        SettingsStore::global(cx)
            .read(cx)
            .settings
            .column_widths
            .get(col)
    })
}

/// Each column's divider is on its right edge, like Explorer's: dragging Size's makes Size wider
/// and leaves the columns before it alone; dragging Name's sizes Name and moves every other
/// column along. Both are saved, Name's too.
#[gpui::test]
fn a_right_edge_divider_sizes_its_own_column(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\w", vec![file("a.txt", 1), file("b.txt", 2)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\w");
    wait_until(cx, &view, "load", loaded(r"C:\w"));
    cx.simulate_resize(gpui::size(px(1600.), px(800.)));
    // The widths shared by every folder (per folder: `column_widths_are_remembered_per_folder`)
    change_settings(cx, |st| st.remember_folder_views = false);
    let before = columns(&view, cx);
    let size = |cols: &[(Col, Pixels, Pixels)]| cols.iter().find(|c| c.0 == Col::Size).copied();
    let (_, size_left, size_w) = size(&before).unwrap();

    drag_divider(&view, cx, Col::Size, px(40.));
    let after = columns(&view, cx);
    assert_eq!(size(&after), Some((Col::Size, size_left, size_w + px(40.))));
    assert_eq!(
        before[..3],
        after[..3],
        "Name, Modified and Type keep their place and width"
    );
    assert_eq!(saved_width(cx, Col::Size), Some(84 + 40));
    let row = view.update(cx, |v, _| v.row_width_for_test()).unwrap();

    let name_w = after[0].2;
    drag_divider(&view, cx, Col::Name, px(-30.));
    let moved = columns(&view, cx);
    assert_eq!(moved[0].2, name_w - px(30.));
    let close = |a: Pixels, b: Pixels| (a - b).abs() < px(0.01);
    for (was, now) in after.iter().zip(&moved).skip(1) {
        assert!(
            close(now.1, was.1 - px(30.)),
            "{:?} moves with Name's edge",
            now.0
        );
        assert_eq!(now.2, was.2, "{:?} keeps its width", now.0);
    }
    let shorter = view.update(cx, |v, _| v.row_width_for_test()).unwrap();
    assert!(close(shorter, row - px(30.)), "rows end with the columns");
    let name_saved = f32::from(name_w - px(30.)).round() as u16;
    assert_eq!(saved_width(cx, Col::Name), Some(name_saved));
    assert_eq!(
        view.update(cx, |v, _| v.sort.column),
        SortColumn::Name,
        "resizing doesn't sort"
    );
}

/// With "Remember view for each folder" on (the default), a column sized in a folder keeps that
/// width there and nowhere else: the folder's memory holds it, the widths shared by every folder
/// stay as they were, and other folders show those. Resetting the folder views puts the shared
/// widths back; with the memory off, sizing a column sizes it for every folder again.
#[gpui::test]
fn column_widths_are_remembered_per_folder(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\a", vec![file("a.txt", 1), file("b.txt", 2)]);
    fs.insert_dir(r"C:\b", vec![file("c.txt", 3)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\a");
    wait_until(cx, &view, "load a", loaded(r"C:\a"));
    cx.simulate_resize(gpui::size(px(1600.), px(800.)));
    apply_prefs(cx);
    let width = |view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col| {
        columns(view, cx)
            .into_iter()
            .find(|c| c.0 == col)
            .map(|c| c.2)
    };
    let go = |view: &Entity<Explorer>, cx: &mut VisualTestContext, path: &'static str| {
        view.update(cx, |v, cx| {
            v.navigate(PathBuf::from(path), NavKind::New, cx);
        });
        wait_until(cx, view, path, loaded(path));
    };
    let remembered = |cx: &mut VisualTestContext, path: &str, col: Col| {
        cx.update(|_, cx| {
            FolderViewStore::global(cx)
                .read(cx)
                .peek(Path::new(path))
                .and_then(|v| v.widths.get(col))
        })
    };
    let shared = width(&view, cx, Col::Size).unwrap();
    let modified = width(&view, cx, Col::Modified);

    drag_divider(&view, cx, Col::Size, px(40.));
    assert_eq!(width(&view, cx, Col::Size), Some(shared + px(40.)));
    assert_eq!(remembered(cx, r"C:\a", Col::Size), Some(shared + px(40.)));
    assert_eq!(
        remembered(cx, r"C:\a", Col::Modified),
        None,
        "only the one sized"
    );
    assert_eq!(saved_width(cx, Col::Size), None, "the shared widths stay");
    assert_eq!(crate::prefs::width(Col::Size), shared);

    // Another folder shows the shared widths; back in the first, its own come back.
    go(&view, cx, r"C:\b");
    assert_eq!(width(&view, cx, Col::Size), Some(shared));
    assert_eq!(remembered(cx, r"C:\b", Col::Size), None);
    go(&view, cx, r"C:\a");
    assert_eq!(width(&view, cx, Col::Size), Some(shared + px(40.)));
    assert_eq!(width(&view, cx, Col::Modified), modified, "unsized: shared");

    // Reset folder views: the shared widths again.
    cx.update(|_, cx| FolderViewStore::global(cx).update(cx, FolderViewStore::clear));
    cx.run_until_parked();
    assert_eq!(width(&view, cx, Col::Size), Some(shared));

    // Memory off: sizing is for every folder, and nothing is remembered.
    change_settings(cx, |st| st.remember_folder_views = false);
    drag_divider(&view, cx, Col::Size, px(20.));
    assert_eq!(
        saved_width(cx, Col::Size),
        Some(f32::from(shared + px(20.)) as u16)
    );
    assert_eq!(remembered(cx, r"C:\a", Col::Size), None);
    go(&view, cx, r"C:\b");
    assert_eq!(width(&view, cx, Col::Size), Some(shared + px(20.)));
}

/// With "Remember view for each folder" on (the default), showing, hiding or moving a column in a
/// folder does it there and nowhere else: the folder's memory holds the columns, the Settings
/// switches and order stay as they were, and other folders show those (new ones included, which a
/// folder with its own columns doesn't follow). Resetting the folder views puts the shared columns
/// back; with the memory off, the header menu switches them for every folder again.
#[gpui::test]
fn columns_shown_and_their_order_are_remembered_per_folder(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\a", vec![file("a.txt", 1)]);
    fs.insert_dir(r"C:\b", vec![file("b.txt", 2)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\a");
    wait_until(cx, &view, "load a", loaded(r"C:\a"));
    cx.simulate_resize(gpui::size(px(1600.), px(800.)));
    apply_prefs(cx);
    let go = |view: &Entity<Explorer>, cx: &mut VisualTestContext, path: &'static str| {
        view.update(cx, |v, cx| {
            v.navigate(PathBuf::from(path), NavKind::New, cx);
        });
        wait_until(cx, view, path, loaded(path));
    };
    let remembered = |cx: &mut VisualTestContext, path: &str| {
        cx.update(|_, cx| {
            FolderViewStore::global(cx)
                .read(cx)
                .peek(Path::new(path))
                .and_then(|v| v.columns)
        })
    };
    let settings = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| SettingsStore::global(cx).read(cx).settings.clone())
    };
    // The header menu's switch for `col`, as a right-click on the header picks it.
    let toggle = |view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col| {
        cx.update(|window, cx| {
            view.update(cx, |v, cx| {
                v.open_header_menu(point(px(300.), px(60.)), window, cx);
            });
        });
        run_command(view, cx, MenuCommand::ToggleColumn(col));
    };
    let shared = header_names(&[Col::Name, Col::Modified, Col::Type, Col::Size]);
    assert_eq!(header_read(cx), shared);

    toggle(&view, cx, Col::Attributes);
    toggle(&view, cx, Col::Type);
    assert_eq!(
        header_read(cx),
        header_names(&[Col::Name, Col::Modified, Col::Attributes, Col::Size])
    );
    let from = header_x(&view, cx, Col::Size);
    let to = header_x(&view, cx, Col::Modified);
    cx.simulate_mouse_down(point(from.0, from.1), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        point(from.0 - px(20.), from.1),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(point(to.0, to.1), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(to.0, to.1), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let own = header_names(&[Col::Name, Col::Size, Col::Modified, Col::Attributes]);
    assert_eq!(header_read(cx), own);
    let layout = remembered(cx, r"C:\a").expect("remembered for the folder");
    assert_eq!(layout.order[0], Col::Size);
    assert!(layout.shows(Col::Attributes) && !layout.shows(Col::Type));
    let st = settings(cx);
    assert!(!st.show_attributes && st.show_type, "the switches stay");
    assert!(
        st.column_order.is_empty(),
        "the order stays: {:?}",
        st.column_order
    );

    // Another folder shows the shared columns; back in the first, its own come back.
    go(&view, cx, r"C:\b");
    assert_eq!(header_read(cx), shared);
    assert_eq!(remembered(cx, r"C:\b"), None);
    go(&view, cx, r"C:\a");
    assert_eq!(header_read(cx), own);

    // A column switched on in Settings shows in folders on the shared columns only.
    change_settings(cx, |st| st.show_extension = true);
    assert_eq!(header_read(cx), own);
    go(&view, cx, r"C:\b");
    assert_eq!(
        header_read(cx),
        header_names(&[
            Col::Name,
            Col::Modified,
            Col::Type,
            Col::Extension,
            Col::Size
        ])
    );
    go(&view, cx, r"C:\a");

    // Reset folder views: the shared columns again.
    cx.update(|_, cx| FolderViewStore::global(cx).update(cx, FolderViewStore::clear));
    cx.run_until_parked();
    assert_eq!(
        header_read(cx),
        header_names(&[
            Col::Name,
            Col::Modified,
            Col::Type,
            Col::Extension,
            Col::Size
        ])
    );

    // Memory off: the header menu switches a column for every folder, and nothing is remembered.
    change_settings(cx, |st| st.remember_folder_views = false);
    toggle(&view, cx, Col::Attributes);
    assert!(settings(cx).show_attributes);
    assert_eq!(remembered(cx, r"C:\a"), None);
}

/// Double-clicking a divider fits the column to what the rows on screen show in it.
#[gpui::test]
fn double_clicking_a_divider_fits_the_column(cx: &mut TestAppContext) {
    let long = "a-rather-long-file-name-to-fit-the-column-to.txt";
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\f", vec![file(long, 1), file("b.txt", 2)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\f");
    wait_until(cx, &view, "load", loaded(r"C:\f"));
    cx.simulate_resize(gpui::size(px(1600.), px(800.)));
    // Fitted for every folder, as the widths are shared with the per-folder memory off
    change_settings(cx, |st| st.remember_folder_views = false);
    let double_click = |view: &Entity<Explorer>, cx: &mut VisualTestContext, col: Col| {
        let (x, y) = divider_x(view, cx, col);
        cx.simulate_click(point(x, y), Modifiers::none());
        cx.simulate_event(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position: point(x, y),
            modifiers: Modifiers::none(),
            click_count: 2,
            first_mouse: false,
        });
        cx.simulate_event(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position: point(x, y),
            modifiers: Modifiers::none(),
            click_count: 2,
        });
        cx.run_until_parked();
    };
    double_click(&view, cx, Col::Name);
    // The test text system draws every character 0.6 em wide: the icon and its gap, the long
    // name at 14 px and a little air.
    let chars = f32::from(u16::try_from(long.len()).unwrap());
    let want =
        (crate::theme::icon() + crate::theme::s_12() + px(chars * 14. * 0.6) + px(4.)).ceil();
    let name = columns(&view, cx)[0].2;
    assert_eq!(name, want);
    let saved = f32::from(want) as u16;
    assert_eq!(saved_width(cx, Col::Name), Some(saved));
    // Type fits its widest label ("TXT File" or the like), narrower than its default.
    double_click(&view, cx, Col::Type);
    let fitted = crate::prefs::width(Col::Type);
    assert!(fitted < crate::theme::col_type(), "{fitted:?}");
    assert_eq!(
        saved_width(cx, Col::Type).map(|w| px(f32::from(w))),
        Some(fitted)
    );
}

/// Painted bounds of `selector`, which must be drawn.
fn drawn(cx: &mut VisualTestContext, selector: &'static str) -> gpui::Bounds<Pixels> {
    cx.debug_bounds(selector)
        .unwrap_or_else(|| panic!("{selector} is not drawn"))
}

/// Drags the preview pane's edge (its left border) by `dx`.
fn drag_preview_edge(cx: &mut VisualTestContext, dx: Pixels) {
    let pane = drawn(cx, "preview-pane");
    let at = point(pane.left() + px(3.), pane.center().y);
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        at + point(dx / 2., px(0.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(at + point(dx, px(0.)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at + point(dx, px(0.)), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

/// A reported layout: a 1600 px window with the sidebar, the preview pane dragged to 336 px,
/// Date created on and some columns sized by hand. The columns fit beside the preview pane
/// (Name gives way, the hand-sized columns keep their widths), also after widening the pane or a
/// column by dragging; once Name is at its minimum the list scrolls, and its end clears the
/// preview pane.
#[gpui::test]
fn columns_fit_beside_the_preview_pane(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\p", vec![file("a.txt", 1), file("b.txt", 2)]);
    let (ws, cx) = setup_workspace(cx, fs, r"C:\p");
    cx.simulate_resize(gpui::size(px(1600.), px(900.)));
    let view = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &view, "load", loaded(r"C:\p"));
    change_settings(cx, |st| {
        st.preview_pane = true;
        st.preview_width = Some(336);
        st.show_created = true;
        st.column_widths.set(Col::Created, Some(149));
        st.column_widths.set(Col::Type, Some(149));
        st.column_widths.set(Col::Size, Some(75));
        // Sized for every folder
        st.remember_folder_views = false;
    });
    assert_eq!(view.update(cx, |v, _| v.fit_for_test()), (true, 336.));
    let hand_sized = |cx: &mut VisualTestContext| {
        [Col::Modified, Col::Created, Col::Type, Col::Size].map(|col| {
            let cols = columns(&view, cx);
            cols.iter().find(|c| c.0 == col).map(|c| c.2)
        })
    };
    let widths = [140., 149., 149., 75.].map(|w| Some(px(w)));
    let size_clears_the_preview = |cx: &mut VisualTestContext, when: &str| {
        let size = drawn(cx, "details-header-size");
        let pane = drawn(cx, "preview-pane");
        assert!(
            size.right() <= pane.left(),
            "{when}: the Size header ends at {:?}, under the preview pane from {:?}",
            size.right(),
            pane.left()
        );
    };
    let scroll_max =
        |cx: &mut VisualTestContext| view.update(cx, |v, _| v.list_scroll_max_for_test().x);

    size_clears_the_preview(cx, "336 px preview");
    assert!(scroll_max(cx) < px(0.5), "fits without scrolling");
    assert_eq!(hand_sized(cx), widths);

    // A wider preview pane: Name narrows to make room, the others keep their widths.
    let name = columns(&view, cx)[0].2;
    drag_preview_edge(cx, px(-100.));
    assert_eq!(view.update(cx, |v, _| v.fit_for_test()), (true, 436.));
    assert_eq!(columns(&view, cx)[0].2, name - px(100.));
    size_clears_the_preview(cx, "436 px preview");
    assert!(scroll_max(cx) < px(0.5), "still fits without scrolling");
    assert_eq!(hand_sized(cx), widths);

    // Sizing Size by hand: its divider follows the cursor (Name holds still during the drag),
    // and Name gives up the room on release, down to its minimum.
    drag_divider(&view, cx, Col::Size, px(40.));
    let widths = [140., 149., 149., 115.].map(|w| Some(px(w)));
    assert_eq!(hand_sized(cx), widths);
    assert_eq!(saved_width(cx, Col::Size), Some(115));
    assert_eq!(columns(&view, cx)[0].2, crate::theme::col_name());

    // Wider still: Name stays at its minimum, and the list scrolls to its last column.
    drag_preview_edge(cx, px(-150.));
    assert_eq!(columns(&view, cx)[0].2, crate::theme::col_name());
    assert_eq!(hand_sized(cx), widths);
    assert!(scroll_max(cx) > px(0.), "too wide for the list: it scrolls");
    let list = view.update(cx, |v, _| v.list_bounds_for_test());
    cx.simulate_event(gpui::ScrollEvent {
        position: list.origin + point(px(80.), px(40.)),
        delta: gpui::ScrollDelta::Pixels(point(px(-2000.), px(0.))),
        ..gpui::ScrollEvent::default()
    });
    cx.run_until_parked();
    size_clears_the_preview(cx, "scrolled to the end");
}

/// Links get their target in the Link target column (read in the background) and "Go to link
/// target", which opens the target's folder with the target selected.
#[gpui::test]
fn link_target_column_and_go_to_target(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(
        r"C:\l",
        vec![
            Entry::new("proj", EntryKind::Link { is_dir: true }, 0, None, 0x410),
            Entry::new(
                "note.txt",
                EntryKind::Link { is_dir: false },
                0,
                None,
                0x400,
            ),
            file("plain.txt", 1),
        ],
    );
    fs.insert_link(r"C:\l\proj", r"D:\code\proj");
    fs.insert_dir(r"D:\code", vec![dir("proj"), file("other.txt", 1)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\l");
    wait_until(cx, &view, "load", loaded(r"C:\l"));
    change_settings(cx, |st| st.show_link_target = true);
    // The column's text is read with its row, as a screen reader reads the other columns.
    let row_read = |cx: &mut VisualTestContext, name: &str| -> Option<String> {
        screen::connect(cx);
        let start = format!("{name}, ");
        screen::Screen::read(cx)
            .with_role("ListBoxOption")
            .map(|n| n.label().to_owned())
            .find(|label| label == name || label.starts_with(&start))
    };
    wait_screen(cx, "link target read", |cx| {
        row_read(cx, "proj").is_some_and(|row| row.ends_with(r", D:\code\proj"))
    });
    let note = row_read(cx, "note.txt").expect("note.txt's row is listed");
    assert!(
        !note.contains(r":\"),
        "unreadable links show nothing: {note}"
    );

    let row = |v: &Explorer, name: &str| names(v).iter().position(|n| n == name);
    let plain = view.update(cx, |v, _| row(v, "plain.txt"));
    right_click(&view, cx, plain);
    let labels = menu_labels(&view, cx).unwrap();
    assert!(
        !labels.contains(&t!("menu.go_to_link_target").into_owned()),
        "{labels:?}"
    );
    let proj = view.update(cx, |v, _| row(v, "proj"));
    right_click(&view, cx, proj);
    let labels = menu_labels(&view, cx).unwrap();
    assert!(
        labels.contains(&t!("menu.go_to_link_target").into_owned()),
        "{labels:?}"
    );
    run_command(&view, cx, MenuCommand::GoToLinkTarget);
    wait_until(cx, &view, "target folder with the target selected", |v| {
        loaded(r"D:\code")(v) && selected_names(v) == ["proj"]
    });
}

/// A folder of pictures at `dir`: each of `shapes` is a PNG of that width and height, named in
/// order `a.png`, `b.png`..., plus a text file. Unique paths per test: the header cache is shared.
fn dimensions_fs(dir: &str, shapes: &[(u32, u32)]) -> Arc<FakeFs> {
    let fs = FakeFs::new();
    let mut entries = vec![file("note.txt", 5)];
    for (i, &(w, h)) in shapes.iter().enumerate() {
        let name = format!(
            "{}.png",
            char::from(b'a' + u8::try_from(i).expect("few shapes"))
        );
        let bytes = png_bytes(w, h);
        entries.push(file(&name, bytes.len() as u64));
        fs.set_content(format!(r"{dir}\{name}"), bytes);
    }
    fs.insert_dir(dir, entries);
    fs
}

/// #151: the Dimensions column is off by default, and a folder shown without it reads no picture
/// header. Turned on, a picture's row shows its width and height once its header is read in the
/// background (the screen reader reads them with the row), and a text file shows nothing. Turned
/// off again, the column goes.
#[gpui::test]
fn dimensions_column_shows_picture_sizes_once_read(cx: &mut TestAppContext) {
    let dir = r"C:\dim151a";
    let (view, cx) = setup(
        cx,
        dimensions_fs(dir, &[(400, 300), (50, 20)]),
        Arc::new(FakeShell::default()),
        dir,
    );
    wait_until(cx, &view, "load", loaded(dir));
    for _ in 0..3 {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert_eq!(
        view.update(cx, |v, _| v.dimension_reads_for_test()),
        0,
        "no header is read while the column is off"
    );
    let columns = view.update(cx, |v, _| v.header_columns_for_test());
    assert!(columns.iter().all(|(c, ..)| *c != Col::Dimensions));

    change_settings(cx, |st| st.show_dimensions = true);
    let row_read = |cx: &mut VisualTestContext, name: &str| -> Option<String> {
        screen::connect(cx);
        let start = format!("{name}, ");
        screen::Screen::read(cx)
            .with_role("ListBoxOption")
            .map(|n| n.label().to_owned())
            .find(|label| label == name || label.starts_with(&start))
    };
    wait_screen(cx, "sizes read", |cx| {
        row_read(cx, "a.png").is_some_and(|row| row.ends_with(", 400 \u{d7} 300"))
            && row_read(cx, "b.png").is_some_and(|row| row.ends_with(", 50 \u{d7} 20"))
    });
    let note = row_read(cx, "note.txt").expect("note.txt's row is listed");
    assert!(!note.contains('\u{d7}'), "a text file has no size: {note}");
    assert_eq!(
        view.update(cx, |v, _| v.dimension_reads_for_test()),
        2,
        "only the two pictures were asked for"
    );

    change_settings(cx, |st| st.show_dimensions = false);
    let columns = view.update(cx, |v, _| v.header_columns_for_test());
    assert!(columns.iter().all(|(c, ..)| *c != Col::Dimensions));
}

/// #151: a click on the Dimensions header sorts by pixel count, largest first (not by width or
/// by file size), once every picture's header is read.
#[gpui::test]
fn dimensions_column_sorts_by_pixel_count(cx: &mut TestAppContext) {
    let dir = r"C:\dim151b";
    // 90 000, 40 000 and 100 000 pixels: by width b comes first, by pixels c does.
    let (view, cx) = setup(
        cx,
        dimensions_fs(dir, &[(300, 300), (400, 100), (100, 1000)]),
        Arc::new(FakeShell::default()),
        dir,
    );
    wait_until(cx, &view, "load", loaded(dir));
    change_settings(cx, |st| st.show_dimensions = true);
    click_header(&view, cx, Col::Dimensions, Modifiers::none());
    wait_until(cx, &view, "sorted by pixels", |v| {
        names(v) == ["c.png", "a.png", "b.png", "note.txt"]
    });
    click_header(&view, cx, Col::Dimensions, Modifiers::none());
    wait_until(cx, &view, "sorted the other way", |v| {
        names(v) == ["note.txt", "b.png", "a.png", "c.png"]
    });
}

/// #454: widening a column past the pane keeps every column reachable. The list gets a sideways
/// scroll range (and its scrollbar), the header and the rows move together, and scrolling to the
/// end brings the last column into view. Narrowing the column again leaves nothing to scroll.
#[gpui::test]
fn widening_a_column_past_the_pane_scrolls_the_columns(cx: &mut TestAppContext) {
    let fs = FakeFs::new();
    fs.insert_dir(r"C:\h", vec![file("a.txt", 1), file("b.txt", 2)]);
    let (view, cx) = setup(cx, fs, Arc::default(), r"C:\h");
    cx.simulate_resize(gpui::size(px(900.), px(600.)));
    wait_until(cx, &view, "load", loaded(r"C:\h"));
    // Name is sized for every folder, so putting the shared width back fits it again
    change_settings(cx, |st| st.remember_folder_views = false);
    let scroll_max =
        |cx: &mut VisualTestContext| view.update(cx, |v, _| v.list_scroll_max_for_test().x);
    let scroll_x = |cx: &mut VisualTestContext| view.update(cx, |v, _| v.list_scroll_for_test().x);
    let size_right = |cx: &mut VisualTestContext| {
        columns(&view, cx)
            .iter()
            .find(|c| c.0 == Col::Size)
            .map_or_default(|c| c.1 + c.2)
    };

    // Everything fits: no sideways range, header and rows at rest.
    assert!(scroll_max(cx) < px(0.5), "fits without scrolling");
    assert_eq!(
        view.update(cx, |v, _| v.header_offset_for_test()),
        Some(px(0.))
    );
    let list = view.update(cx, |v, _| v.list_bounds_for_test());
    assert!(size_right(cx) <= list.right());

    // Name made much wider than the pane: the last column is pushed past the pane's edge, but the
    // list can scroll to it.
    drag_divider(&view, cx, Col::Name, px(700.));
    let list = view.update(cx, |v, _| v.list_bounds_for_test());
    let row = view.update(cx, |v, _| v.row_width_for_test());
    assert!(row > Some(list.size.width), "{row:?} in {list:?}");
    assert!(scroll_max(cx) > px(0.), "wider than the pane: it scrolls");
    assert!(
        size_right(cx) > list.right(),
        "the last column starts out of reach"
    );

    // A sideways wheel scrolls rows and header together, up to the end.
    cx.simulate_event(gpui::ScrollEvent {
        position: list.origin + point(px(80.), px(40.)),
        delta: gpui::ScrollDelta::Pixels(point(px(-5000.), px(0.))),
        ..gpui::ScrollEvent::default()
    });
    cx.run_until_parked();
    assert_eq!(scroll_x(cx), -scroll_max(cx), "scrolled to the end");
    assert_eq!(
        view.update(cx, |v, _| v.header_offset_for_test()),
        Some(scroll_x(cx)),
        "the header follows the rows"
    );
    assert!(
        size_right(cx) <= list.right(),
        "the last column is reachable: ends at {:?}, pane ends at {:?}",
        size_right(cx),
        list.right()
    );
    // Header and rows clip at the same left edge (the list's, where the inset is), and a column's
    // header sits right over its cells, scrolled or not.
    assert_eq!(
        drawn(cx, "details-header-box").left(),
        list.left(),
        "the header clips where the rows do"
    );
    let type_header = columns(&view, cx)
        .iter()
        .find(|c| c.0 == Col::Type)
        .map_or_default(|c| c.1);
    assert!(
        (drawn(cx, "cell-type").left() - type_header).abs() < px(1.),
        "Type's cells at {:?}, its header at {type_header:?}",
        drawn(cx, "cell-type").left()
    );
    let first_row = drawn(cx, "row-0");
    assert!(
        (first_row.right() - size_right(cx) - crate::theme::s_16()).abs() < px(1.),
        "rows end where the header does: {:?} vs {:?}",
        first_row.right(),
        size_right(cx)
    );

    // Back to a width that fits: nothing left to scroll, everything back in line.
    view.update(cx, |_, cx| {
        crate::prefs::set_width(Col::Name, None, cx);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(scroll_max(cx) < px(0.5), "fits again");
    assert_eq!(
        scroll_x(cx),
        px(0.),
        "offset after fitting again, range {:?}",
        scroll_max(cx)
    );
    assert_eq!(
        view.update(cx, |v, _| v.header_offset_for_test()),
        Some(px(0.)),
        "header after fitting again, list at {:?}",
        scroll_x(cx)
    );
}
