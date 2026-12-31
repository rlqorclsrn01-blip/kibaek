// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! kibaek's "New window" panel (Ctrl+Alt+Shift+N, the button at the sidebar's top): the windows
//! prepared ahead, by name, each opened in a window of its own as it was when it was closed, and
//! the way to make another. They are the saved workspaces (`saved_workspaces.rs`), which keep up
//! with the window that shows them; this is only another way to them.

use std::path::Path;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, EventEmitter, FocusHandle, Focusable,
    KeyBinding, MouseDownEvent, Pixels, SharedString, Subscription, Window, actions, div, point,
    prelude::*, svg,
};

use super::Workspace;
use crate::a11y::A11yExt as _;
use crate::assets::Icon;
use crate::components::{Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize};
use crate::keynav::KeyStop as _;
use crate::redraw::Stores;
use crate::saved_workspaces::{SavedWorkspace, WorkspaceStore, clean_name, same_name};
use crate::settings::{Session, SessionSplit, SessionTab};
use crate::text_input::{InputEvent, RenameEnd, TextInput, rename_box};
use crate::theme::{self, UiFont as _};

actions!(windows_panel, [PanelNext, PanelPrev, PanelClose]);

const CONTEXT: &str = "WindowsPanel";

pub(super) fn bind_keys(cx: &mut App) {
    let ctx = Some(CONTEXT);
    cx.bind_keys([
        KeyBinding::new("tab", PanelNext, ctx),
        KeyBinding::new("shift-tab", PanelPrev, ctx),
        KeyBinding::new("escape", PanelClose, ctx),
    ]);
}

/// What a new window starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    One,
    Two,
    /// The tabs of the window the panel is in.
    AsNow,
}

/// What the panel asks the window to do. It closes after any but the last two.
#[derive(Clone, Debug)]
pub(super) enum PanelEvent {
    Close,
    Open(String),
    Create { name: String, kind: NewWindowKind },
    Rename { from: String, to: String },
    Delete(String),
}

/// [`Kind`], as the window hears it.
#[derive(Clone, Copy, Debug)]
pub(super) struct NewWindowKind(Kind);

pub(super) struct WindowsPanel {
    workspace: gpui::WeakEntity<Workspace>,
    /// The button that opened it, whose click closes it again.
    opener: Option<Bounds<Pixels>>,
    name: Entity<TextInput>,
    kind: Kind,
    /// The window being renamed in its row.
    renaming: Option<(String, Entity<TextInput>, [Subscription; 2])>,
    scope: FocusHandle,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<PanelEvent> for WindowsPanel {}

impl Focusable for WindowsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.scope.clone()
    }
}

/// The folder a saved window shows first, and whether it has two panes.
fn shows(saved: &SavedWorkspace) -> (Option<&Path>, bool) {
    let ix = match &saved.split {
        Some(split) => split.shown[0],
        None => saved.active,
    };
    let tab = saved.tabs.get(ix).or_else(|| saved.tabs.first());
    let folder = tab.and_then(|tab| tab.panes.first());
    let two = saved.split.is_some() || tab.is_some_and(|tab| tab.panes.len() > 1);
    (folder.map(std::path::PathBuf::as_path), two)
}

impl WindowsPanel {
    fn new(
        workspace: gpui::WeakEntity<Workspace>,
        opener: Option<Bounds<Pixels>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| TextInput::new(t!("windows.name").into_owned(), cx).key_stop());
        let scope = cx.focus_handle();
        window.focus(&name.read(cx).focus_handle(cx), cx);
        let mut subscriptions = crate::redraw::follow(Stores::WORKSPACES, cx);
        subscriptions.push(cx.subscribe(&name, |this, _, event, cx| match event {
            InputEvent::Confirm => this.create(cx),
            InputEvent::Cancel => cx.emit(PanelEvent::Close),
            InputEvent::Changed => cx.notify(),
        }));
        // The keyboard went elsewhere in the window: the panel doesn't stay over it.
        subscriptions.push(cx.on_focus_out(&scope, window, |_, _, window, cx| {
            if window.is_window_active() {
                cx.emit(PanelEvent::Close);
            }
        }));
        Self {
            workspace,
            opener,
            name,
            kind: Kind::Two,
            renaming: None,
            scope,
            _subscriptions: subscriptions,
        }
    }

    /// The name typed, unless another window has it. `None` while it is empty.
    fn typed(&self, cx: &App) -> Option<Result<String, ()>> {
        let name = clean_name(&self.name.read(cx).committed_text());
        let taken = WorkspaceStore::try_global(cx)
            .is_some_and(|store| store.read(cx).workspaces().get(&name).is_some());
        (!name.is_empty()).then_some(if taken { Err(()) } else { Ok(name) })
    }

    fn create(&self, cx: &mut Context<Self>) {
        if let Some(Ok(name)) = self.typed(cx) {
            let kind = NewWindowKind(self.kind);
            cx.emit(PanelEvent::Create { name, kind });
        }
    }

    fn start_rename(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let field = |cx: &mut Context<TextInput>| TextInput::new("", cx);
        let (input, events) = rename_box(
            field,
            name.to_owned(),
            window,
            cx,
            |this: &mut Self, end, window, cx| {
                let Some((from, input, _)) = this.renaming.take() else {
                    return;
                };
                // Left by a click, the keyboard is where that put it.
                if end != RenameEnd::Blur {
                    window.focus(&this.scope, cx);
                }
                let to = clean_name(&input.read(cx).committed_text());
                if end != RenameEnd::Escape && !to.is_empty() && to != from {
                    cx.emit(PanelEvent::Rename { from, to });
                }
                cx.notify();
            },
        );
        window.focus(&input.read(cx).focus_handle(cx), cx);
        self.renaming = Some((name.to_owned(), input, events));
        cx.notify();
    }

    /// Row `ix`: a saved window, its folder, and what is done with it.
    #[expect(
        clippy::too_many_lines,
        reason = "the row's parts, left to right, and what each does"
    )]
    fn render_row(
        &self,
        ix: usize,
        saved: &SavedWorkspace,
        open: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let name = saved.name.clone();
        let (folder, two) = shows(saved);
        let folder = folder.map(|path| path.display().to_string());
        let row = div()
            .flex_none()
            .h(theme::scaled_px(48.))
            .flex()
            .items_center()
            .gap(theme::s_2())
            .pr(theme::s_4())
            .rounded(theme::r_8());
        if let Some((_, input, _)) = self.renaming.as_ref().filter(|(of, ..)| *of == name) {
            return row
                .pl(theme::s_8())
                .child(crate::place_names::rename_box(input.clone()))
                .into_any_element();
        }
        let (to_open, to_rename, to_delete) = (name.clone(), name.clone(), name.clone());
        let delete_tip = if open {
            t!("windows.close_first")
        } else {
            t!("windows.delete")
        };
        row.hover(|s| s.bg(theme::wash()))
            .child(
                div()
                    .id(("saved-window", ix))
                    .debug_selector(move || format!("saved-window-{ix}"))
                    .a11y_button(name.clone())
                    .key_stop()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .px(theme::s_8())
                    .flex()
                    .items_center()
                    .gap(theme::s_12())
                    .rounded(theme::r_8())
                    .cursor_pointer()
                    .child(kind_icon(if two { Kind::Two } else { Kind::One }))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().text_size(theme::fs_14()).child(name))
                            .children(folder.map(|folder| {
                                div()
                                    .truncate()
                                    .text_size(theme::fs_12())
                                    .text_color(theme::text_muted())
                                    .child(folder)
                            })),
                    )
                    .when(open, |d| {
                        d.child(
                            div()
                                .debug_selector(move || format!("saved-window-{ix}-open"))
                                .flex_none()
                                .text_size(theme::fs_12())
                                .text_color(theme::signal())
                                .child(t!("windows.open_now").into_owned()),
                        )
                    })
                    .on_click(cx.listener(move |_, _: &ClickEvent, _, cx| {
                        cx.emit(PanelEvent::Open(to_open.clone()));
                    })),
            )
            .child(
                IconButton::new(
                    ("saved-window-rename", ix),
                    Icon::Rename,
                    t!("menu.rename").into_owned(),
                )
                .size(IconButtonSize::Medium)
                .quiet()
                .selector(format!("saved-window-{ix}-rename"))
                .key_stop()
                .tooltip(super::tooltip(t!("menu.rename").into_owned()))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.start_rename(&to_rename, window, cx);
                })),
            )
            .child(
                IconButton::new(
                    ("saved-window-delete", ix),
                    Icon::Trash,
                    t!("windows.delete").into_owned(),
                )
                .size(IconButtonSize::Medium)
                .quiet()
                .danger(!open)
                .disabled(open)
                .selector(format!("saved-window-{ix}-delete"))
                .key_stop()
                .tooltip(super::tooltip(delete_tip.into_owned()))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    // The button goes with its row; the keyboard stays in the panel.
                    window.focus(&this.scope, cx);
                    cx.emit(PanelEvent::Delete(to_delete.clone()));
                })),
            )
            .into_any_element()
    }

    /// The saved windows, which scroll when there are many.
    fn render_list(&self, cx: &Context<Self>) -> AnyElement {
        let list = WorkspaceStore::try_global(cx).map_or_else(Vec::new, |store| {
            store.read(cx).workspaces().list().to_vec()
        });
        // This window is being drawn, so it can't be asked among the others.
        let own = (self.workspace.upgrade()).and_then(|ws| ws.read(cx).shown_workspace_name(cx));
        let rows: Vec<AnyElement> = list
            .iter()
            .enumerate()
            .map(|(ix, saved)| {
                let open = own
                    .as_deref()
                    .is_some_and(|own| same_name(own, &saved.name))
                    || super::saved::window_showing(&saved.name, None, cx).is_some();
                self.render_row(ix, saved, open, cx)
            })
            .collect();
        div()
            .id("saved-windows")
            .flex_initial()
            .min_h_0()
            .max_h(theme::scaled_px(48. * 7.))
            .overflow_y_scroll()
            .px(theme::s_8())
            .py(theme::s_4())
            .bg(theme::wash())
            .flex()
            .flex_col()
            .when(rows.is_empty(), |d| {
                d.child(
                    div()
                        .p(theme::s_8())
                        .text_color(theme::text_muted())
                        .child(t!("windows.none").into_owned()),
                )
            })
            .children(rows)
            .into_any_element()
    }

    /// One of the three things a new window starts with.
    fn render_kind(&self, kind: Kind, cx: &Context<Self>) -> AnyElement {
        let (id, label) = match kind {
            Kind::One => ("new-window-one", t!("windows.one_pane")),
            Kind::Two => ("new-window-two", t!("windows.two_panes")),
            Kind::AsNow => ("new-window-as-now", t!("windows.as_now")),
        };
        let picked = self.kind == kind;
        div()
            .id(id)
            .debug_selector(move || id.to_owned())
            .a11y(
                gpui::Role::RadioButton,
                SharedString::from(label.clone().into_owned()),
            )
            .aria_toggled(crate::a11y::toggled(picked))
            .key_stop()
            .flex_1()
            .min_w_0()
            .h(theme::scaled_px(64.))
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(theme::s_6())
            .rounded(theme::r_8())
            .border_1()
            .cursor_pointer()
            .map(|d| {
                if picked {
                    d.border_color(theme::signal()).bg(theme::signal_wash())
                } else {
                    d.border_color(theme::line()).hover(|s| s.bg(theme::wash()))
                }
            })
            .child(kind_icon(kind))
            .child(div().text_size(theme::fs_12()).child(label.into_owned()))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.kind = kind;
                cx.notify();
            }))
            .into_any_element()
    }
}

/// The picture of a window with one pane or two, or of this one.
fn kind_icon(kind: Kind) -> impl IntoElement {
    let icon = match kind {
        Kind::One => Icon::Window,
        Kind::Two => Icon::Split,
        Kind::AsNow => Icon::Copy,
    };
    svg()
        .path(icon.path())
        .flex_none()
        .size(theme::s_20())
        .text_color(theme::text_muted())
}

impl Render for WindowsPanel {
    #[expect(
        clippy::too_many_lines,
        reason = "the panel's layout, read top to bottom"
    )]
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::redraw::drawing(cx.entity_id());
        let view = window.viewport_size();
        let margin = theme::s_8();
        let at = match self.opener {
            Some(button) => point(button.left(), button.bottom() + theme::s_6()),
            None => point(theme::s_12(), theme::h_bar()),
        };
        let typed = self.typed(cx);
        let ready = matches!(typed, Some(Ok(_)));
        let title = t!("windows.title").into_owned();
        let panel = div()
            .id("windows-panel")
            .debug_selector(|| "windows-panel".to_owned())
            .a11y(gpui::Role::Dialog, title.clone())
            .key_context(CONTEXT)
            .track_focus(&self.scope)
            .on_action(cx.listener(|this, _: &PanelNext, window, cx| {
                crate::keynav::next_within(&this.scope, window, cx);
            }))
            .on_action(cx.listener(|this, _: &PanelPrev, window, cx| {
                crate::keynav::prev_within(&this.scope, window, cx);
            }))
            .on_action(cx.listener(|_, _: &PanelClose, _, cx| cx.emit(PanelEvent::Close)))
            .occlude()
            .on_mouse_down_out(cx.listener(|this, e: &MouseDownEvent, _, cx| {
                // On the button that opened it the click closes it.
                if !this.opener.is_some_and(|b| b.contains(&e.position)) {
                    cx.emit(PanelEvent::Close);
                }
            }))
            .w(theme::width_for_text(396.))
            .max_w(view.width - margin * 2.)
            .max_h(view.height - margin * 2.)
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(theme::r_12())
            .bg(theme::overlay())
            .shadow(theme::elev_menu())
            .ui_font()
            .text_size(theme::fs_13())
            .text_color(theme::text())
            .child(
                div()
                    .flex_none()
                    .h(theme::h_bar())
                    .pl(theme::s_16())
                    .pr(theme::s_8())
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_size(theme::fs_14())
                            .font_weight(theme::FW_STRONG)
                            .child(title),
                    )
                    .child(
                        IconButton::new("windows-panel-close", Icon::Close, t!("toast.close"))
                            .size(IconButtonSize::Medium)
                            .quiet()
                            .key_stop()
                            .on_click(cx.listener(|_, _: &ClickEvent, _, cx| {
                                cx.emit(PanelEvent::Close);
                            })),
                    ),
            )
            .child(self.render_list(cx))
            .child(
                div()
                    .flex_none()
                    .p(theme::s_16())
                    .border_t_1()
                    .border_color(theme::line())
                    .flex()
                    .flex_col()
                    .gap(theme::s_12())
                    .child(div().flex().gap(theme::s_8()).children(
                        [Kind::One, Kind::Two, Kind::AsNow].map(|kind| self.render_kind(kind, cx)),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(theme::s_8())
                            .child(
                                crate::components::field(&self.name, window, cx)
                                    .debug_selector(|| "new-window-name".to_owned())
                                    .flex_1()
                                    .min_w_0(),
                            )
                            .child(
                                Button::new(
                                    "new-window-create",
                                    t!("workspaces.create").into_owned(),
                                )
                                .variant(ButtonVariant::Primary)
                                .size(ButtonSize::Regular)
                                .key_stop()
                                .disabled(!ready)
                                .on_click(cx.listener(
                                    |this, _: &ClickEvent, _, cx| {
                                        this.create(cx);
                                    },
                                )),
                            ),
                    )
                    .when(matches!(typed, Some(Err(()))), |d| {
                        d.child(crate::components::error_line(
                            t!("windows.name_taken").into_owned(),
                        ))
                    }),
            );
        gpui::deferred(
            gpui::anchored()
                .position(at)
                .anchor(gpui::Anchor::TopLeft)
                .snap_to_window_with_margin(margin)
                .child(panel),
        )
        .with_priority(1)
    }
}

/// A tab on `panes`.
fn tab_on(panes: Vec<std::path::PathBuf>) -> SessionTab {
    SessionTab {
        panes,
        active_pane: 0,
        ratio: 0.5,
        pinned: false,
        name: None,
        synced: false,
        home: false,
        page: None,
        expanded: Vec::new(),
        searches: Vec::new(),
        other: serde_json::Map::new(),
    }
}

impl Workspace {
    /// Opens the panel, or closes it when it is open.
    pub(super) fn toggle_windows_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.windows_panel.is_some() {
            self.close_windows_panel(window, cx);
            return;
        }
        let opener = self.sidebar.read(cx).windows_button.get();
        let ws = cx.entity().downgrade();
        let panel = cx.new(|cx| WindowsPanel::new(ws, opener, window, cx));
        let events = cx.subscribe_in(&panel, window, |this, _, event, window, cx| match event {
            PanelEvent::Close => this.close_windows_panel(window, cx),
            PanelEvent::Open(name) => {
                this.close_windows_panel(window, cx);
                // The one this window shows is in front already.
                let here = this.shown_workspace_name(cx);
                if !here.is_some_and(|here| same_name(&here, name)) {
                    this.open_workspace_window(name, cx);
                }
            }
            PanelEvent::Create { name, kind } => {
                this.close_windows_panel(window, cx);
                this.create_saved_window(name, *kind, cx);
            }
            PanelEvent::Rename { from, to } => this.rename_saved_window(from, to, cx),
            PanelEvent::Delete(name) => this.delete_workspace(name, cx),
        });
        self.windows_panel = Some((panel, events));
        cx.notify();
    }

    fn close_windows_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((panel, _)) = self.windows_panel.take() else {
            return;
        };
        let scope = panel.read(cx).scope.clone();
        if scope.contains_focused(window, cx) || window.focused(cx).is_none() {
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Saves a new window called `name`, and opens it.
    fn create_saved_window(
        &self,
        name: &str,
        NewWindowKind(kind): NewWindowKind,
        cx: &mut Context<Self>,
    ) {
        let home = super::home();
        let split = SessionSplit {
            right_from: 1,
            shown: [0, 1],
            ratio: 0.5,
            synced: false,
            other: serde_json::Map::new(),
        };
        // Two panes are two tabs beside each other with the tabs on top, else a split tab.
        let (tabs, split) = match kind {
            Kind::AsNow => {
                let now = self.workspace_snapshot(cx);
                (now.tabs, now.split)
            }
            Kind::One => (vec![tab_on(vec![home])], None),
            Kind::Two if Self::horizontal_tabs(cx) => (
                vec![tab_on(vec![home.clone()]), tab_on(vec![home])],
                Some(split),
            ),
            Kind::Two => (vec![tab_on(vec![home.clone(), home])], None),
        };
        let active = match kind {
            Kind::AsNow => self.active,
            Kind::One | Kind::Two => 0,
        };
        let session = Session {
            active: active.min(tabs.len().saturating_sub(1)),
            tabs,
            workspace: None,
            split,
            other: serde_json::Map::new(),
        };
        let made = WorkspaceStore::global(cx).update(cx, |store, cx| {
            store.update(|w| w.save_window(name, &session), cx)
        });
        if let Ok(name) = made {
            self.open_workspace_window(&name, cx);
        }
    }

    fn rename_saved_window(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        let renamed = WorkspaceStore::global(cx)
            .update(cx, |store, cx| store.update(|w| w.rename(from, to), cx));
        match renamed {
            Ok(to) => self.workspace_renamed(from, &to, cx),
            Err(_) => self.active_view().update(cx, |view, cx| {
                view.notice.text = Some(t!("windows.name_taken").into_owned());
                cx.notify();
            }),
        }
    }
}
