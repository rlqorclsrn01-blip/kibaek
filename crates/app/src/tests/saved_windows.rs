// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! GPUI tests for kibaek's "New window" panel (`workspace/windows_panel.rs`): windows made ahead,
//! opened in a window of their own, and opened again as they were when they were closed.

use super::kit::{change, click_at, folders, p};
use super::*;
use crate::saved_workspaces::{SavedWorkspace, WorkspaceStore};
use crate::workspace::SavedWindows;

fn window(cx: &mut TestAppContext) -> &mut VisualTestContext {
    let (ws, cx) = setup_workspace(cx, folders(&[r"C:\w", r"C:\x"]), r"C:\w");
    let first = ws.update(cx, |ws, _| ws.active_view().clone());
    wait_until(cx, &first, "load", loaded(r"C:\w"));
    cx.simulate_resize(gpui::size(gpui::px(1200.), gpui::px(900.)));
    cx
}

fn windows(cx: &VisualTestContext) -> Vec<gpui::WindowHandle<Workspace>> {
    (cx.windows().into_iter())
        .filter_map(|w| w.downcast::<Workspace>())
        .collect()
}

fn saved(cx: &mut VisualTestContext) -> Vec<SavedWorkspace> {
    cx.update(|_, cx| {
        WorkspaceStore::global(cx)
            .read(cx)
            .workspaces()
            .list()
            .to_vec()
    })
}

fn open_panel(cx: &mut VisualTestContext) {
    cx.dispatch_action(SavedWindows);
    kit::refresh(cx);
    assert!(kit::drawn(cx, "windows-panel"));
}

fn press(cx: &mut VisualTestContext, selector: &str) {
    let at = kit::bounds(cx, selector).center();
    click_at(cx, at);
    kit::refresh(cx);
}

/// Makes the window `name` as `kind` says, and returns it.
fn make(cx: &mut VisualTestContext, name: &str, kind: &str) -> gpui::WindowHandle<Workspace> {
    let before = windows(cx);
    open_panel(cx);
    press(cx, kind);
    press(cx, "new-window-name");
    cx.simulate_input(name);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    (windows(cx).into_iter())
        .find(|w| !before.contains(w))
        .expect("it opens in a window of its own")
}

/// Each kind makes a window with the panes it says, saved under its name.
#[gpui::test]
fn a_window_is_made_and_opened(cx: &mut TestAppContext) {
    let cx = window(cx);
    make(cx, "One", "new-window-one");
    make(cx, "Two", "new-window-two");
    make(cx, "Now", "new-window-as-now");
    let saved = saved(cx);
    let panes = |name: &str| {
        let w = saved.iter().find(|w| w.name == name).expect("saved");
        w.tabs[0].panes.len() + usize::from(w.split.is_some())
    };
    assert_eq!((panes("One"), panes("Two"), panes("Now")), (1, 2, 1));
    let now = saved.iter().find(|w| w.name == "Now").expect("saved");
    assert_eq!(now.tabs[0].panes, [p(r"C:\w")]);
    assert_eq!(windows(cx).len(), 4);
}

/// A name that is taken makes nothing, and says so by staying open.
#[gpui::test]
fn a_taken_name_makes_no_window(cx: &mut TestAppContext) {
    let cx = window(cx);
    make(cx, "Work", "new-window-one");
    open_panel(cx);
    press(cx, "new-window-name");
    cx.simulate_input("work");
    cx.simulate_keystrokes("enter");
    kit::refresh(cx);
    assert!(kit::drawn(cx, "windows-panel"));
    assert_eq!((saved(cx).len(), windows(cx).len()), (1, 2));
}

/// One already open is brought forward instead of opened twice, and can't be deleted. Closed and
/// opened again, it shows the folder it was closed on, where it was.
#[gpui::test]
fn a_window_opens_as_it_was_closed(cx: &mut TestAppContext) {
    let cx = window(cx);
    let work = make(cx, "Work", "new-window-one");
    open_panel(cx);
    assert!(kit::drawn(cx, "saved-window-0-open"));
    press(cx, "saved-window-0-delete");
    assert_eq!(saved(cx).len(), 1, "it is open");
    press(cx, "saved-window-0");
    assert_eq!(windows(cx).len(), 2, "no second one");

    let size = gpui::size(gpui::px(1000.), gpui::px(640.));
    let mut its = VisualTestContext::from_window(work.into(), cx);
    let ws = work.root(&mut its).expect("open");
    ws.update(&mut its, |ws, cx| {
        let view = ws.active_view().clone();
        view.update(cx, |e, cx| e.navigate(p(r"C:\x"), NavKind::New, cx));
    });
    let view = ws.update(&mut its, |ws, _| ws.active_view().clone());
    wait_until(&mut its, &view, "x", loaded(r"C:\x"));
    its.simulate_resize(size);
    its.run_until_parked();
    its.update(|window, _| window.remove_window());
    drop((ws, view));
    // The next update lets go of what the test held of the window.
    cx.update(|_, _| ());
    assert_eq!(windows(cx).len(), 1);
    let closed = saved(cx).remove(0);
    assert_eq!(closed.tabs[0].panes, [p(r"C:\x")]);
    let place = closed.place.expect("it keeps where it was");
    assert_eq!((place.width, place.height), (1000., 640.));

    open_panel(cx);
    assert!(!kit::drawn(cx, "saved-window-0-open"));
    press(cx, "saved-window-0");
    cx.run_until_parked();
    let again = (windows(cx).into_iter())
        .find(|w| {
            Some(w.window_id()) != cx.update(|window, _| Some(window.window_handle().window_id()))
        })
        .expect("opened again");
    let mut its = VisualTestContext::from_window(again.into(), cx);
    assert_eq!(its.update(|window, _| window.viewport_size()), size);
    let ws = again.root(&mut its).expect("open");
    let shown = ws.update(&mut its, |ws, cx| tab_paths(ws, cx));
    assert_eq!(shown, [Some(p(r"C:\x"))]);
    change(&mut its, |st| st.folder_groups = Some(Vec::new()));
    kit::refresh(&mut its);
    assert!(kit::drawn(&mut its, "window-name"), "it says which it is");
}

/// A window that is closed is renamed in its row and deleted from the list.
#[gpui::test]
fn a_closed_window_is_renamed_and_deleted(cx: &mut TestAppContext) {
    let cx = window(cx);
    let work = make(cx, "Work", "new-window-one");
    VisualTestContext::from_window(work.into(), cx).update(|window, _| window.remove_window());
    cx.run_until_parked();
    open_panel(cx);
    press(cx, "saved-window-0-rename");
    cx.simulate_keystrokes("ctrl-a");
    cx.simulate_input("Cable");
    cx.simulate_keystrokes("enter");
    kit::refresh(cx);
    assert_eq!(saved(cx)[0].name, "Cable");
    press(cx, "saved-window-0-delete");
    assert!(saved(cx).is_empty());
}
