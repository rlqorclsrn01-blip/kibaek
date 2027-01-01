// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! kibaek's folder groups in the sidebar, after the places: each a card with its title, "⋯" and
//! "+", and under them its folders, one plain row each. A row under the pointer shows "1" and "2",
//! which open its folder in the left or the right pane.
//!
//! The groups are lists of their own (`settings/folder_groups.rs`), so a folder may be in several
//! and a row's key has the group's name in it. A title drags its group and a row its folder: a
//! line shows where it goes, and nothing moves before it is let go. Files and tabs join a group
//! as they join the favorites (`pindrop.rs`).

use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::{
    AnimationExt as _, AnyElement, App, ClickEvent, Context, DragMoveEvent, MouseButton,
    MouseDownEvent, Pixels, Render, SharedString, Stateful, Window, div, prelude::*,
};

use super::favorites::favorite_label;
use super::groups::{frame_inset, group_key};
use super::tree::cut_off;
use super::{
    DraggedPin, FileDropTarget as _, Sidebar, SidebarAction, SidebarEvent, SidebarRow, row,
};
use crate::a11y::{A11yExt as _, item_label};
use crate::assets::Icon;
use crate::components::{Button, IconButton, IconButtonSize};
use crate::explorer::drop_policy::{Insert, Role};
use crate::explorer::{Added, DropPlace, Edges, TakesDrops as _};
use crate::key_reorder::{KeyMove, position_text, target};
use crate::settings::{FavoriteGroup, PinSlot, SettingsStore};
use crate::theme;
use crate::workspace::pindrop::{self, PinDrops as _};
use crate::workspace::sidebar_keys::{Movable, NavRow};
use crate::workspace::{DraggedTab, Workspace, tooltip};

/// Where a group or a row being dragged goes when it is let go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum GroupDrop {
    /// Before this group, or after the last one.
    Group(usize),
    /// Before row `at` of a group, or after its last.
    Row { group: usize, at: usize },
}

/// A group being dragged by its title.
#[derive(Clone)]
pub(super) struct DraggedFolderGroup(SharedString);

/// A folder's row being dragged out of the group called `group`.
#[derive(Clone)]
pub(super) struct DraggedFolderRow {
    group: String,
    path: PathBuf,
}

/// What follows the pointer during either drag: the name of what was taken.
struct Lifted(SharedString);

impl Render for Lifted {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().child(
            theme::lifted(div())
                .debug_selector(|| "folder-group-lifted".to_owned())
                .max_w(theme::sidebar_full_width())
                .h(theme::h_row_side())
                .px(theme::s_12())
                .flex()
                .items_center()
                .rounded(theme::r_8())
                .text_size(theme::fs_14())
                .text_color(theme::text())
                .child(div().min_w_0().truncate().child(self.0.clone())),
        )
    }
}

/// The key of the row of `path` in the group called `group` among the sidebar's rows.
fn row_key(group: &str, path: &Path) -> SharedString {
    format!("folder-group:{group}:{}", path.display()).into()
}

/// The place `after` or before item `ix`.
const fn beside(ix: usize, after: bool) -> usize {
    if after { ix + 1 } else { ix }
}

/// The menu of the title of the group called `name`, number `ix` of `count`.
fn title_menu(name: &str, ix: usize, count: usize) -> Vec<SidebarRow> {
    let to = |to: usize| SidebarAction::MoveGroup {
        name: name.to_owned(),
        to,
    };
    let mut rows = vec![row(
        t!("menu.rename"),
        SidebarAction::RenameGroup(name.to_owned()),
    )];
    if ix > 0 {
        rows.push(row(t!("layout.move_up"), to(ix - 1)));
    }
    if ix + 1 < count {
        rows.push(row(t!("layout.move_down"), to(ix + 1)));
    }
    rows.push(row(
        t!("sidebar.delete_group"),
        SidebarAction::DeleteGroup(name.to_owned()),
    ));
    rows
}

/// The menu of the row of `path` in the group called `group`.
fn row_menu(group: &str, path: &Path) -> Vec<SidebarRow> {
    let place = || path.to_path_buf();
    let side = |side| SidebarAction::OpenInPane {
        path: place(),
        side,
    };
    vec![
        row(t!("sidebar.open_in_first"), side(0)),
        row(t!("sidebar.open_in_second"), side(1)),
        row(
            t!("sidebar.open_in_new_tab"),
            SidebarAction::OpenInNewTab(place()),
        ),
        row(
            t!("menu.open_new_window"),
            SidebarAction::OpenInNewWindow(place()),
        ),
        row(
            t!("sidebar.add_to_group"),
            SidebarAction::GroupsFor(place()),
        ),
        row(t!("menu.copy_path"), SidebarAction::CopyPath(place())),
        row(
            t!("menu.properties"),
            SidebarAction::Properties(place(), true),
        ),
        row(
            t!("sidebar.remove_from_group"),
            SidebarAction::RemoveFromGroup {
                path: place(),
                group: group.to_owned(),
            },
        ),
    ]
}

/// "Add to group ›" of the folder at `path`: the groups that don't have it yet, and "New group…".
pub(super) fn add_rows(path: &Path, groups: &[FavoriteGroup]) -> Vec<SidebarRow> {
    let without = groups.iter().filter(|g| !g.items.iter().any(|p| p == path));
    let mut rows: Vec<SidebarRow> = without
        .map(|group| {
            let to = SidebarAction::MoveToGroup {
                path: path.to_path_buf(),
                group: Some(group.name.clone()),
                now: false,
            };
            row((&*group.name).into(), to)
        })
        .collect();
    rows.push(row(
        t!("sidebar.new_group"),
        SidebarAction::NewGroup(path.to_path_buf()),
    ));
    rows
}

/// What a group's title does for the keyboard and screen readers.
fn title_nav(name: &str, folded: bool, (ix, count): (usize, usize)) -> NavRow {
    let (open, expand, menu) = (name.to_owned(), name.to_owned(), name.to_owned());
    NavRow {
        depth: 1,
        expanded: Some(!folded),
        open: Rc::new(move |_, _, cx| toggle(&open, cx)),
        expand: Some(Rc::new(move |_, want, cx| {
            if want == folded {
                toggle(&expand, cx);
            }
        })),
        menu: Some(Rc::new(move |_, _| title_menu(&menu, ix, count))),
        pin: Some(Movable::Group(name.to_owned())),
        section: None,
    }
}

/// The same for the row of `path`, at `slot`, in the group called `group`.
fn row_nav(group: &str, path: &Path, slot: PinSlot) -> NavRow {
    let (group, open, menu) = (group.to_owned(), path.to_path_buf(), path.to_path_buf());
    NavRow {
        depth: 2,
        expanded: None,
        open: Rc::new(move |this, window, cx| {
            this.open_clicked(open.clone(), gpui::Modifiers::default(), window, cx);
        }),
        expand: None,
        menu: Some(Rc::new(move |_, _| row_menu(&group, &menu))),
        pin: Some(Movable::Favorite(path.to_path_buf(), slot)),
        section: None,
    }
}

/// Folds the group called `name` to its title, or opens it.
fn toggle(name: &str, cx: &mut App) {
    SettingsStore::global(cx).update(cx, |s, cx| {
        s.update(|st| st.toggle_folder_group(name), cx);
    });
}

impl Sidebar {
    /// The cards of the groups, each one item of the places' list, the first of them item `at`.
    pub(super) fn render_folder_groups(
        &self,
        current: Option<&Path>,
        at: usize,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !cx.has_active_drag() {
            self.group_drop.set(None);
        }
        let groups = SettingsStore::global(cx)
            .read(cx)
            .settings
            .groups_of_folders()
            .to_vec();
        let count = groups.len();
        groups
            .iter()
            .enumerate()
            .map(|(ix, group)| {
                // A new group may be below the list's end: its box is brought into view.
                if self.group_rename_starts(&group.name) {
                    self.places_scroll.scroll_to_item(at + ix);
                }
                self.folder_group(group, (ix, count), current, cx)
            })
            .collect()
    }

    /// The row the insertion line of group `ix` is at, if something dragged goes in there; past
    /// its last row, the group takes it as a whole.
    fn takes_at(&self, ix: usize) -> Option<usize> {
        match (self.group_drop.get(), self.pin_target.slot()) {
            (Some(GroupDrop::Row { group, at }), _)
            | (None, Some(PinSlot::Group { group, at }))
                if group == ix =>
            {
                Some(at)
            }
            _ => None,
        }
    }

    /// Group `ix` of `count`: its frame, and the room around it.
    fn folder_group(
        &self,
        group: &FavoriteGroup,
        (ix, count): (usize, usize),
        current: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let takes = self.takes_at(ix).filter(|_| cx.has_active_drag());
        let lit = takes.is_some_and(|at| group.collapsed || at >= group.items.len());
        let end = PinSlot::Group {
            group: ix,
            at: usize::MAX,
        };
        let mut inside = vec![self.folder_group_title(group, (ix, count), current, cx)];
        if !group.collapsed {
            if group.items.is_empty() {
                inside.push(empty_hint(ix));
            }
            inside.extend(self.folder_rows(group, ix, takes, current, cx));
        }
        let frame = div()
            .id(("folder-group", ix))
            .debug_selector(move || format!("folder-group-{ix}"))
            .relative()
            .px(theme::s_2())
            .when(!group.collapsed, |d| d.pb(theme::s_2()))
            .rounded(theme::r_8())
            .border_1()
            .map(|d| {
                if lit {
                    d.border_color(theme::signal_line())
                        .bg(theme::signal_wash())
                } else {
                    d.border_color(theme::line()).bg(theme::tray())
                }
            })
            .flex()
            .flex_col()
            .gap(theme::s_2())
            .children(inside)
            .drop_target(Workspace::favorites_gap_place(
                end,
                &format!("folder-group-{ix}"),
                self.workspace.clone(),
            ))
            .on_drag_move(
                self.on_window(move |this, e: &DragMoveEvent<DraggedTab>, _, cx| {
                    this.pin_hover_at(end, e, cx);
                }),
            )
            .on_drag_move(
                self.on_window(move |this, e: &DragMoveEvent<DraggedPin>, _, cx| {
                    this.pin_hover_at(end, e, cx);
                }),
            )
            .with_pin_drops(&self.workspace)
            .on_drop(
                self.on_window(move |this, dragged: &DraggedPin, window, cx| {
                    this.drop_pin_in_list(dragged, end, window, cx);
                }),
            );
        let line = match self.group_drop.get().filter(|_| cx.has_active_drag()) {
            Some(GroupDrop::Group(to)) if to == ix => Some(true),
            Some(GroupDrop::Group(to)) if to == count && ix + 1 == count => Some(false),
            _ => None,
        };
        div()
            .id(("folder-group-place", ix))
            // Not squeezed by a list that scrolls.
            .flex_none()
            .relative()
            .py(theme::s_2())
            .on_drag_move(cx.listener(
                move |this, e: &DragMoveEvent<DraggedFolderGroup>, _, cx| {
                    let after = e.event.position.y > e.bounds.center().y;
                    this.drop_goes(GroupDrop::Group(beside(ix, after)), e, cx);
                },
            ))
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DraggedFolderRow>, _, cx| {
                    let end = GroupDrop::Row {
                        group: ix,
                        at: usize::MAX,
                    };
                    this.drop_goes(end, e, cx);
                }),
            )
            .child(frame)
            .children(line.map(|before| pindrop::insertion_mark(false, before)))
            .into_any_element()
    }

    /// Something of the groups is dragged over a place that takes it at `to`: a line shows it.
    fn drop_goes<T: 'static>(&self, to: GroupDrop, e: &DragMoveEvent<T>, cx: &mut Context<Self>) {
        if e.bounds.contains(&e.event.position) && self.group_drop.replace(Some(to)) != Some(to) {
            cx.notify();
        }
    }

    /// A group's title, with "⋯" and "+". A click folds the group or opens it, and it drags the
    /// group.
    #[expect(
        clippy::too_many_lines,
        reason = "the title's parts, left to right, and what each does"
    )]
    fn folder_group_title(
        &self,
        group: &FavoriteGroup,
        (ix, count): (usize, usize),
        current: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let name: SharedString = group.name.clone().into();
        let (folded, held) = (group.collapsed, group.items.len());
        let renaming = self.group_rename_box(&name);
        let buttons = IconButtonSize::Compact;
        let cut_tip = if renaming.is_none() {
            let used = theme::h_ctl_xs() * 2. + theme::s_8() * 2. + theme::s_20();
            let room = self.places_width() - frame_inset() * 2. - used;
            cut_off(&name, theme::FW_STRONG, room, cx)
        } else {
            None
        };
        let key = group_key(&name);
        let (toggled, menu_of, more_of) = (name.clone(), name.clone(), name.clone());
        let more = IconButton::new(
            ("folder-group-more", ix),
            Icon::More,
            t!("sidebar.group_menu"),
        )
        .size(buttons)
        .quiet()
        .selector(format!("folder-group-more-{ix}"))
        .tooltip(tooltip(t!("sidebar.group_menu").into_owned()))
        .on_click(cx.listener(move |_, e: &ClickEvent, _, cx| {
            cx.emit(SidebarEvent::OpenMenu {
                position: e.position(),
                items: title_menu(&more_of, ix, count),
            });
        }));
        let here = current.map(Path::to_path_buf);
        let add = IconButton::new(
            ("folder-group-add", ix),
            Icon::Plus,
            t!("sidebar.add_here_to_group"),
        )
        .size(buttons)
        .quiet()
        .disabled(here.is_none())
        .selector(format!("folder-group-add-{ix}"))
        .tooltip(tooltip(t!("sidebar.add_here_to_group").into_owned()))
        .on_click({
            let name = name.clone();
            self.on_window(move |_, _: &ClickEvent, _, cx| {
                if let Some(here) = &here {
                    Workspace::add_folder_to_group(here, &name, cx);
                }
            })
        });
        let title = div()
            .id(key.clone())
            .debug_selector(move || format!("folder-group-title-{ix}"))
            .a11y_lazy(gpui::Role::TreeItem, || {
                item_label(&name, &[tn!("info.items", held)])
            })
            .aria_level(0)
            .aria_expanded(!folded)
            // Its folders' rows are read as under it.
            .a11y_tree_row(Some(&key), None)
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .h(theme::h_row_side())
            .pl(theme::s_8())
            .rounded(theme::r_8())
            .cursor_pointer()
            .text_size(theme::fs_14())
            .child(match renaming {
                Some(input) => crate::place_names::rename_box(input),
                None => div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(theme::FW_STRONG)
                    .text_color(theme::signal())
                    .child(name.clone())
                    .into_any_element(),
            })
            .when(folded, |d| {
                d.child(
                    div()
                        .debug_selector(move || format!("folder-group-count-{ix}"))
                        .flex_none()
                        .px(theme::s_4())
                        .text_size(theme::fs_12())
                        .text_color(theme::text_subtle())
                        .child(arke_core::format::format_count(held)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    // A click on a button doesn't fold the group too, nor drag it.
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(more)
                    .child(add),
            )
            .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                toggle(&toggled, cx);
                cx.notify();
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(SidebarEvent::OpenMenu {
                        position: e.position,
                        items: title_menu(&menu_of, ix, count),
                    });
                }),
            )
            .on_drag(DraggedFolderGroup(name.clone()), |dragged, _, _, cx| {
                let name = dragged.0.clone();
                cx.new(|_| Lifted(name))
            })
            .when_some(cut_tip, |d, tip| d.tooltip(tooltip(tip)));
        self.nav_row(
            title,
            key,
            false,
            move || title_nav(&name, folded, (ix, count)),
            self.workspace.clone(),
        )
        .into_any_element()
    }

    /// The rows of the folders of open group `ix`. `takes`: the row something dragged goes before.
    fn folder_rows(
        &self,
        group: &FavoriteGroup,
        ix: usize,
        takes: Option<usize>,
        current: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let labels: Vec<String> = {
            let settings = &SettingsStore::global(cx).read(cx).settings;
            let places = self.places(cx);
            let named = group.items.iter();
            named
                .map(|path| favorite_label(settings, places, path))
                .collect()
        };
        let last = group.items.len();
        (group.items.iter().zip(labels).enumerate())
            .map(|(at, (path, label))| {
                let line = match takes {
                    Some(to) if to == at => Some(true),
                    Some(to) if to >= last && at + 1 == last => Some(false),
                    _ => None,
                };
                let here = current == Some(path.as_path());
                let slot = PinSlot::Group { group: ix, at };
                self.folder_row(&group.name, slot, path, (label, here), cx)
                    .children(line.map(|before| pindrop::insertion_mark(false, before)))
                    .map(|el| flash(el, path))
            })
            .collect()
    }

    /// The row of the folder at `path`, called `label`, at `slot` in the group called `group`.
    #[expect(
        clippy::too_many_lines,
        reason = "the row's parts, left to right, and what each does"
    )]
    fn folder_row(
        &self,
        group: &str,
        slot: PinSlot,
        path: &Path,
        (label, here): (String, bool),
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let (list, at) = pindrop::place_item(slot);
        let ix = slot.group().unwrap_or_default();
        let key = row_key(group, path);
        let shared: Rc<Path> = Rc::from(path);
        let (open, middle, menu_of) = (Rc::clone(&shared), Rc::clone(&shared), Rc::clone(&shared));
        let row_chrome = theme::s_8() * 2. + theme::icon() + theme::s_8();
        let room = self.places_width() - frame_inset() * 2. - row_chrome;
        let cut_tip = cut_off(&label, gpui::FontWeight::NORMAL, room, cx);
        let ws = self.workspace.clone();
        // The folder takes files; at its thin edges, dragged folders join the group beside it.
        let place = DropPlace::folder(path, Role::Favorite, Workspace::tab_target(&self.workspace))
            .edges(Edges::TopBottom)
            .item(list, at)
            .key(key.clone())
            .on_add(move |added, _, cx| {
                if let Added::Favorites { items, at: side } = added {
                    let at = beside(at, side == Insert::After);
                    let slot = PinSlot::Group { group: ix, at };
                    let _ = ws.update(cx, |ws, cx| ws.pin_paths(&items, slot, cx));
                }
            });
        let slot_by = move |y: Pixels, middle: Pixels| PinSlot::Group {
            group: ix,
            at: beside(at, y > middle),
        };
        let menu_group = group.to_owned();
        let dragged = DraggedFolderRow {
            group: group.to_owned(),
            path: path.to_path_buf(),
        };
        let lifted: SharedString = label.clone().into();
        let hover: SharedString = format!("hover-{key}").into();
        let row = div()
            .id(key.clone())
            .group(hover.clone())
            .a11y_lazy(gpui::Role::TreeItem, || label.clone())
            .debug_selector(move || format!("folder-group-{ix}-row-{at}"))
            .aria_level(1)
            .a11y_tree_row(None, Some(&group_key(group)))
            .when(here, |d| d.aria_selected(true).bg(theme::selection()))
            .when(!here, |d| d.hover(|s| s.bg(theme::wash())))
            .relative()
            .h(theme::h_row_side())
            .flex()
            .flex_none()
            .items_center()
            .gap(theme::s_8())
            .px(theme::s_8())
            .rounded(theme::r_8())
            .cursor_pointer()
            .text_size(theme::fs_14())
            .child(self.tree_folder_icon(shared, cx))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(theme::text())
                    .child(label),
            )
            .child(Self::pane_buttons(&hover, path, (ix, at), cx))
            .with_file_drop(place, cx)
            .on_drag_move(
                self.on_window(move |this, e: &DragMoveEvent<DraggedTab>, _, cx| {
                    let slot = slot_by(e.event.position.y, e.bounds.center().y);
                    this.pin_hover_at(slot, e, cx);
                }),
            )
            .on_drag_move(
                self.on_window(move |this, e: &DragMoveEvent<DraggedPin>, _, cx| {
                    let slot = slot_by(e.event.position.y, e.bounds.center().y);
                    this.pin_hover_at(slot, e, cx);
                }),
            )
            .on_drag_move(
                cx.listener(move |this, e: &DragMoveEvent<DraggedFolderRow>, _, cx| {
                    let at = beside(at, e.event.position.y > e.bounds.center().y);
                    this.drop_goes(GroupDrop::Row { group: ix, at }, e, cx);
                }),
            )
            .on_drag(dragged, move |_, _, _, cx| {
                let name = lifted.clone();
                cx.new(|_| Lifted(name))
            })
            .on_click(cx.listener(move |_, e: &ClickEvent, _, cx| {
                // One open per click, however many clicks.
                if e.click_count() <= 1 {
                    cx.emit(SidebarEvent::Open {
                        path: open.to_path_buf(),
                        modifiers: e.modifiers(),
                    });
                }
            }))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    cx.emit(SidebarEvent::OpenMiddle {
                        path: middle.to_path_buf(),
                        modifiers: e.modifiers,
                    });
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, e: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(SidebarEvent::OpenMenu {
                        position: e.position,
                        items: row_menu(&menu_group, &menu_of),
                    });
                }),
            )
            .when_some(cut_tip, |d, tip| d.tooltip(tooltip(tip)));
        self.nav_row(
            row,
            key,
            here,
            || row_nav(group, path, slot),
            self.workspace.clone(),
        )
    }

    /// "1" and "2" over the end of a row while the pointer is on it (`hover`: the row's group):
    /// the left and the right pane.
    fn pane_buttons(
        hover: &SharedString,
        path: &Path,
        (ix, at): (usize, usize),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let button = |side: usize, tip: String| {
            let path = path.to_path_buf();
            let selector = format!("folder-group-{ix}-row-{at}-pane-{}", side + 1);
            div()
                .id(("folder-pane", side))
                .debug_selector(move || selector)
                .a11y_button(tip.clone())
                .size(theme::s_20())
                .flex()
                .items_center()
                .justify_center()
                .rounded(theme::r_4())
                .border_1()
                .border_color(theme::line_strong())
                .bg(theme::frame_solid())
                .text_size(theme::fs_12())
                .text_color(theme::text())
                .hover(|s| s.bg(theme::signal()).text_color(theme::on_signal()))
                .child((side + 1).to_string())
                .tooltip(tooltip(tip))
                .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                    cx.emit(SidebarEvent::Action(SidebarAction::OpenInPane {
                        path: path.clone(),
                        side,
                    }));
                }))
        };
        div()
            .absolute()
            .right(theme::s_4())
            .top_0()
            .h_full()
            .flex()
            .items_center()
            .gap(theme::s_4())
            .invisible()
            .group_hover(hover.clone(), gpui::Styled::visible)
            // The press is the button's: it neither opens the row nor drags it.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(button(0, t!("sidebar.open_in_first").into_owned()))
            .child(button(1, t!("sidebar.open_in_second").into_owned()))
    }

    /// "New group" under the places, in view however far they are scrolled.
    pub(super) fn new_group_button(&self) -> AnyElement {
        div()
            .flex_none()
            .py(theme::s_4())
            .child(
                Button::new("new-folder-group", t!("sidebar.new_group_name"))
                    .icon(Icon::Plus)
                    .on_click(self.on_window(|this, _: &ClickEvent, window, cx| {
                        this.new_folder_group(None, window, cx);
                    }))
                    .into_div()
                    .w_full(),
            )
            .into_any_element()
    }

    /// Lets the sidebar take a group or a folder's row wherever in it the drag ends: it goes where
    /// the line was.
    pub(super) fn takes_group_drops(&self, sidebar: Stateful<gpui::Div>) -> Stateful<gpui::Div> {
        sidebar
            .on_drop(self.on_window(|this, dragged: &DraggedFolderGroup, _, cx| {
                let name = dragged.0.clone();
                if let Some(GroupDrop::Group(to)) = this.take_group_drop(cx) {
                    Workspace::drop_folder_group(&name, to, cx);
                }
            }))
            .on_drop(self.on_window(|this, dragged: &DraggedFolderRow, _, cx| {
                if let Some(GroupDrop::Row { group, at }) = this.take_group_drop(cx) {
                    let (from, path) = (dragged.group.clone(), dragged.path.clone());
                    SettingsStore::global(cx).update(cx, |s, cx| {
                        s.update(|st| st.move_in_folder_groups(&path, &from, group, at), cx);
                    });
                }
            }))
    }
}

/// The row of a folder just added lights up for a moment.
fn flash(row: Stateful<gpui::Div>, path: &Path) -> AnyElement {
    match crate::workspace::pin_flash(path) {
        Some(serial) => row
            .with_animation(
                ("folder-row-flash", serial as usize),
                gpui::Animation::new(crate::motion::FLASH),
                |el, t| el.bg(theme::blend(theme::signal_wash(), theme::clear(), t)),
            )
            .into_any_element(),
        None => row.into_any_element(),
    }
}

/// What an open group shows while it has no folders.
fn empty_hint(ix: usize) -> AnyElement {
    div()
        .debug_selector(move || format!("folder-group-hint-{ix}"))
        .flex_none()
        .px(theme::s_8())
        .py(theme::s_4())
        .text_size(theme::fs_12())
        .text_color(theme::text_subtle())
        .child(t!("sidebar.folder_group_empty").into_owned())
        .into_any_element()
}

/// Changes the settings' groups with `change`.
fn change<R: Default>(
    change: impl FnOnce(&mut crate::settings::Settings) -> R,
    cx: &mut Context<Workspace>,
) -> R {
    let mut out = R::default();
    SettingsStore::global(cx).update(cx, |s, cx| s.update(|st| out = change(st), cx));
    cx.notify();
    out
}

impl Workspace {
    fn take_group_drop(&self, cx: &mut Context<Self>) -> Option<GroupDrop> {
        cx.notify();
        self.sidebar.update(cx, |s, cx| {
            cx.notify();
            s.group_drop.take()
        })
    }

    /// The group called `name` let go before group `to`, counted with it still where it was.
    fn drop_folder_group(name: &str, to: usize, cx: &mut Context<Self>) {
        change(
            |st| {
                if let Some(from) = st.folder_group_named(name) {
                    st.move_folder_group(name, to - usize::from(from < to));
                }
            },
            cx,
        );
    }

    /// Makes an empty group, or one with the folder `first`, its title at once the box to name it
    /// in.
    pub(super) fn new_folder_group(
        &mut self,
        first: Option<&Path>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let name = change(
            |st| {
                let name = st.add_folder_group(&t!("sidebar.new_group_name"));
                if let (Some(first), Some(ix)) = (first, st.folder_group_named(&name)) {
                    st.add_to_folder_group(ix, 0, &[first.to_path_buf()]);
                }
                name
            },
            cx,
        );
        self.start_group_rename(&name, window, cx);
    }

    /// Adds the folder at `path` last to the group called `name`, which opens for it; one it has
    /// already stays where it is. Its row lights up either way.
    pub(super) fn add_folder_to_group(path: &Path, name: &str, cx: &mut Context<Self>) {
        change(
            |st| {
                let Some(ix) = st.folder_group_named(name) else {
                    return;
                };
                let group = &st.groups_of_folders()[ix];
                let (folded, has) = (group.collapsed, group.items.iter().any(|p| p == path));
                if folded {
                    st.toggle_folder_group(name);
                }
                if !has {
                    st.add_to_folder_group(ix, usize::MAX, &[path.to_path_buf()]);
                }
            },
            cx,
        );
        crate::workspace::flash_pin(path.to_path_buf());
    }

    /// Shift+Alt with the arrows on a group's title: it moves among the groups.
    pub(super) fn move_folder_group_by_key(&self, name: &str, to: KeyMove, cx: &mut Context<Self>) {
        let settings = &SettingsStore::global(cx).read(cx).settings;
        let count = settings.groups_of_folders().len();
        let Some(place) = settings
            .folder_group_named(name)
            .and_then(|at| target(at, count, to))
        else {
            return;
        };
        change(|st| st.move_folder_group(name, place), cx);
        self.moved_by_key(item_label(name, &[position_text(place, count)]), cx);
    }

    /// The same on the row of `path` at place `at` of group `group`: within it, and past its ends
    /// into the open group beside it. The keyboard stays on the row.
    pub(super) fn move_folder_row_by_key(
        &self,
        path: &Path,
        (group, at): (usize, usize),
        to: KeyMove,
        cx: &mut Context<Self>,
    ) {
        let settings = &SettingsStore::global(cx).read(cx).settings;
        let Some(PinSlot::Group { group: goes, at }) = settings.folder_key_slot(group, at, to)
        else {
            return;
        };
        let groups = settings.groups_of_folders();
        let (from, into) = (groups[group].name.clone(), groups[goes].name.clone());
        let (place, count) = change(
            |st| {
                st.move_in_folder_groups(path, &from, goes, at);
                let items = &st.groups_of_folders()[goes].items;
                let place = items.iter().position(|p| p == path);
                (place.unwrap_or_default(), items.len())
            },
            cx,
        );
        self.sidebar.read(cx).keys.go_to(row_key(&into, path));
        self.moved_by_key(item_label(&into, &[position_text(place, count)]), cx);
    }

    /// Opens `path` in the left pane (`side` 0) or the right one, which is split off first if
    /// there is only one.
    pub(in crate::workspace) fn open_in_side(
        &mut self,
        path: PathBuf,
        side: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shown = self.shown();
        let Some(spot) = shown.get(side) else {
            self.split(self.active, path, window, cx);
            return;
        };
        let view = self.view_at(spot).clone();
        self.activate_pane(spot.tab, spot.pane, window, cx);
        // A pinned tab keeps its folder: beside it another one, on the same side.
        if self.active_pinned_elsewhere(&path, cx) {
            self.open_child_tab(spot.tab, path, true, window, cx);
        } else {
            view.update(cx, |e, cx| e.navigate(path, arke_core::NavKind::New, cx));
        }
    }
}
