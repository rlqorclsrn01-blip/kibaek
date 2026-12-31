// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for kibaek's folder groups (`workspace/sidebar/folder_groups.rs`): made, filled,
//! folded, opened in either pane, and moved by dragging.

use gpui::{Bounds, Modifiers, MouseButton, Pixels, Point, point, px};

use super::favorites::{
    bounds, change, click, current, drag_to, drawn, p, pick_up, refresh, window,
};
use super::*;
use crate::settings::{FavoriteGroup, Settings};

/// "Work" with `a b`, and "Home" with `b c`: `b` is in both.
fn grouped(st: &mut Settings) {
    let group = |name: &str, items: &[&str]| FavoriteGroup {
        name: name.to_owned(),
        items: items.iter().map(|name| p(name)).collect(),
        ..FavoriteGroup::default()
    };
    st.folder_groups = Some(vec![group("Work", &["a", "b"]), group("Home", &["b", "c"])]);
}

/// The groups, each with its folders: `Work: a b`.
fn groups(cx: &mut VisualTestContext) -> Vec<String> {
    (current(cx).folder_groups.unwrap_or_default().iter())
        .map(|group| {
            let items: Vec<_> = (group.items.iter())
                .map(|path| path.file_name().unwrap_or_default().to_string_lossy())
                .collect();
            format!("{}: {}", group.name, items.join(" "))
        })
        .collect()
}

fn press(cx: &mut VisualTestContext, selector: &str) {
    let at = bounds(cx, selector).center();
    click(cx, at);
}

fn drag(cx: &mut VisualTestContext, selector: &str, to: Point<Pixels>) {
    let from = bounds(cx, selector);
    pick_up(cx, from);
    cx.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
    refresh(cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    refresh(cx);
    cx.update(|_, cx| assert!(!cx.has_active_drag()));
}

fn low(row: Bounds<Pixels>) -> Point<Pixels> {
    point(row.center().x, row.bottom() - px(3.))
}

fn high(row: Bounds<Pixels>) -> Point<Pixels> {
    point(row.center().x, row.top() + px(3.))
}

/// The folder each pane of the shown tab shows.
fn panes(ws: &Entity<Workspace>, cx: &mut VisualTestContext) -> Vec<Option<PathBuf>> {
    ws.update(cx, |ws, cx| {
        (ws.pane_views().iter())
            .map(|view| view.read(cx).display_path().map(Path::to_path_buf))
            .collect()
    })
}

/// The button under the groups makes one, ready to be named; "+" puts the folder shown in it, once.
#[gpui::test]
fn a_group_is_made_and_filled(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, |st| st.folder_groups = Some(Vec::new()));
    refresh(cx);
    press(cx, "new-folder-group");
    cx.simulate_keystrokes("enter");
    refresh(cx);
    assert_eq!(current(cx).folder_groups.expect("groups").len(), 1);
    assert!(drawn(cx, "folder-group-hint-0"), "it says how to fill it");

    for _ in 0..2 {
        press(cx, "folder-group-add-0");
    }
    let items = current(cx).folder_groups.expect("groups")[0].items.clone();
    assert_eq!(items, [PathBuf::from(r"C:\w")]);
    assert!(!drawn(cx, "folder-group-hint-0"));
}

/// A click on the title folds the group, which then shows how many folders it has.
#[gpui::test]
fn a_title_folds_its_group(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    assert!(drawn(cx, "folder-group-0-row-1"));
    press(cx, "folder-group-title-0");
    assert!(!drawn(cx, "folder-group-0-row-1"));
    assert!(drawn(cx, "folder-group-count-0"));
    assert!(drawn(cx, "folder-group-1-row-1"), "the other is as it was");
}

/// A group dragged by its title goes where the line shows it, below or above another.
#[gpui::test]
fn a_group_is_dragged_to_another_place(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    let below = low(bounds(cx, "folder-group-1"));
    drag(cx, "folder-group-title-0", below);
    assert_eq!(groups(cx), ["Home: b c", "Work: a b"]);
    let above = high(bounds(cx, "folder-group-0"));
    drag(cx, "folder-group-title-1", above);
    assert_eq!(groups(cx), ["Work: a b", "Home: b c"]);
}

/// Esc lets go of a group without moving it.
#[gpui::test]
fn esc_leaves_a_dragged_group_where_it_was(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    let title = bounds(cx, "folder-group-title-0");
    pick_up(cx, title);
    let below = low(bounds(cx, "folder-group-1"));
    cx.simulate_mouse_move(below, Some(MouseButton::Left), Modifiers::none());
    refresh(cx);
    cx.simulate_keystrokes("escape");
    refresh(cx);
    cx.simulate_mouse_up(below, MouseButton::Left, Modifiers::none());
    refresh(cx);
    assert_eq!(groups(cx), ["Work: a b", "Home: b c"]);
}

/// A folder's row is dragged within its group and to another. One the other has stays one there.
#[gpui::test]
fn a_folder_is_dragged_between_groups(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    let first = high(bounds(cx, "folder-group-0-row-0"));
    drag(cx, "folder-group-0-row-1", first);
    assert_eq!(groups(cx), ["Work: b a", "Home: b c"]);
    let last = low(bounds(cx, "folder-group-1-row-1"));
    drag(cx, "folder-group-0-row-1", last);
    assert_eq!(groups(cx), ["Work: b", "Home: b c a"]);
}

/// A folder dragged from the file list goes in the group it is dropped on.
#[gpui::test]
fn a_folder_of_the_list_is_dropped_in_a_group(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    let title = bounds(cx, "folder-group-title-0").center();
    drag_to(cx, "d", title);
    assert_eq!(groups(cx), ["Work: a b d", "Home: b c"]);
}

/// "2" on a row opens its folder in the right pane, splitting when there is one pane; "1" in the
/// left one.
#[gpui::test]
fn a_folder_opens_in_the_pane_picked(cx: &mut TestAppContext) {
    let (ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    for (row, side) in [("folder-group-0-row-0", 2), ("folder-group-1-row-1", 1)] {
        let at = bounds(cx, row).center();
        cx.simulate_mouse_move(at, None, Modifiers::none());
        refresh(cx);
        press(cx, &format!("{row}-pane-{side}"));
    }
    assert_eq!(panes(&ws, cx), [Some(p("c")), Some(p("a"))]);
    assert!(drawn(cx, "pane-number-1") && drawn(cx, "pane-number-2"));
}

/// Deleting a group is undone from the toast, and touches no folder.
#[gpui::test]
fn a_deleted_group_comes_back(cx: &mut TestAppContext) {
    let (_ws, cx) = window(cx);
    change(cx, grouped);
    refresh(cx);
    side_menus::right_click(cx, "folder-group-title-0");
    side_menus::pick(cx, &t!("sidebar.delete_group"));
    refresh(cx);
    assert_eq!(groups(cx), ["Home: b c"]);
    press(cx, "toast-notice-action-0");
    assert_eq!(groups(cx), ["Work: a b", "Home: b c"]);
}
