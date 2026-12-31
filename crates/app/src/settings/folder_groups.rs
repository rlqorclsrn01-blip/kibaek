// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! kibaek's folder groups: named lists of folders in the sidebar, under the drives.
//!
//! Unlike the groups of favorites (`groups.rs`), they are lists of their own, apart from
//! `pinned`: the same folder can be in several of them, on the tiles too, and what is done to one
//! row does nothing to the others. While they are on ([`Settings::folder_groups`] is some), a
//! [`PinSlot::Group`] is a place in one of them: there are no groups of favorites then.

use std::path::{Path, PathBuf};

use super::{FavoriteGroup, PinSlot, Settings};
use crate::key_reorder::KeyMove;

/// A group taken out ([`Settings::remove_folder_group`]): what Undo puts back.
#[derive(Clone)]
pub(crate) struct TakenGroup {
    at: usize,
    group: FavoriteGroup,
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// `name`, or with the first number that makes it one no group has. `but`: a group that may.
fn free_name(groups: &[FavoriteGroup], name: &str, but: Option<usize>) -> String {
    let taken = |name: &str| {
        let mut others = groups.iter().enumerate();
        others.any(|(ix, g)| Some(ix) != but && same_name(&g.name, name))
    };
    if !taken(name) {
        return name.to_owned();
    }
    // One of these is free: they are one more than the groups.
    (2..=groups.len() + 2)
        .map(|n| format!("{name} {n}"))
        .find(|name| !taken(name))
        .unwrap_or_default()
}

/// Each path once, where it is first.
fn once_each(items: &mut Vec<PathBuf>) {
    let mut seen = std::collections::HashSet::new();
    items.retain(|path| seen.insert(crate::place_names::key(path)));
}

impl Settings {
    /// Whether the sidebar has the folder groups, in place of the favorites' list.
    pub(crate) const fn has_folder_groups(&self) -> bool {
        self.folder_groups.is_some()
    }

    /// The folder groups, in order; none while they are off.
    pub(crate) fn groups_of_folders(&self) -> &[FavoriteGroup] {
        self.folder_groups.as_deref().unwrap_or_default()
    }

    /// Turns the folder groups on, once: the groups of favorites become the first ones, and the
    /// folders listed under the tiles a last one called `rest`, folded, so none is lost. Favorite
    /// files stay in the list: a group has folders.
    pub(crate) fn start_folder_groups(&mut self, rest: &str) {
        if self.folder_groups.is_some() {
            return;
        }
        let ungrouped = self.ungrouped();
        let files = &self.favorite_files;
        let folders = |items: &[PathBuf]| -> Vec<PathBuf> {
            let folders = items.iter().filter(|p| !files.contains(p));
            folders.cloned().collect()
        };
        let listed = folders(&self.pinned[..ungrouped]);
        let mut groups: Vec<FavoriteGroup> = (self.favorite_groups.iter())
            .map(|group| FavoriteGroup {
                items: folders(&group.items),
                ..group.clone()
            })
            .collect();
        if !listed.is_empty() {
            groups.push(FavoriteGroup {
                name: free_name(&groups, rest, None),
                collapsed: true,
                items: listed,
            });
        }
        self.favorite_groups.clear();
        self.pinned.retain(|p| self.favorite_files.contains(p));
        self.folder_groups = Some(groups);
    }

    /// The groups of a file just read: each with a name of its own, and each folder in it once.
    pub(super) fn check_folder_groups(&mut self) {
        let Some(read) = self.folder_groups.take() else {
            return;
        };
        let mut groups: Vec<FavoriteGroup> = Vec::with_capacity(read.len());
        for mut group in read {
            group.name = free_name(&groups, &group.name, None);
            once_each(&mut group.items);
            groups.push(group);
        }
        self.folder_groups = Some(groups);
    }

    /// The place of the group called `name`.
    pub(crate) fn folder_group_named(&self, name: &str) -> Option<usize> {
        let mut groups = self.groups_of_folders().iter();
        groups.position(|g| same_name(&g.name, name))
    }

    fn folder_group_mut(&mut self, name: &str) -> Option<&mut FavoriteGroup> {
        let ix = self.folder_group_named(name)?;
        self.folder_groups.as_mut()?.get_mut(ix)
    }

    /// Makes an empty group, the last one, called `name` or like it. Returns its name.
    pub(crate) fn add_folder_group(&mut self, name: &str) -> String {
        let groups = self.folder_groups.get_or_insert_default();
        let name = free_name(groups, name, None);
        groups.push(FavoriteGroup {
            name: name.clone(),
            ..FavoriteGroup::default()
        });
        name
    }

    /// Gives the group called `name` a new one; empty keeps the one it has. Returns the name it
    /// has now, if there is such a group.
    pub(crate) fn rename_folder_group(&mut self, name: &str, new: &str) -> Option<String> {
        let ix = self.folder_group_named(name)?;
        let new = crate::place_names::clean_name(new);
        let groups = self.folder_groups.as_mut()?;
        if !new.is_empty() {
            groups[ix].name = free_name(groups, &new, Some(ix));
        }
        Some(groups[ix].name.clone())
    }

    /// Folds the group called `name` to its title, or opens it.
    pub(crate) fn toggle_folder_group(&mut self, name: &str) {
        if let Some(group) = self.folder_group_mut(name) {
            group.collapsed = !group.collapsed;
        }
    }

    /// Moves the group called `name` to place `to` among the groups, past the end meaning last.
    pub(crate) fn move_folder_group(&mut self, name: &str, to: usize) {
        if let Some(from) = self.folder_group_named(name)
            && let Some(groups) = self.folder_groups.as_mut()
        {
            let group = groups.remove(from);
            groups.insert(to.min(groups.len()), group);
        }
    }

    /// Takes the group called `name` out, with its rows; the folders themselves stay on the disk.
    pub(crate) fn remove_folder_group(&mut self, name: &str) -> Option<TakenGroup> {
        let at = self.folder_group_named(name)?;
        let group = self.folder_groups.as_mut()?.remove(at);
        Some(TakenGroup { at, group })
    }

    /// Undoes [`Self::remove_folder_group`].
    pub(crate) fn put_back_folder_group(&mut self, taken: &TakenGroup) {
        let groups = self.folder_groups.get_or_insert_default();
        let mut group = taken.group.clone();
        group.name = free_name(groups, &group.name, None);
        groups.insert(taken.at.min(groups.len()), group);
    }

    /// Puts `folders` in group `group` from place `at` on, in their order (past the end: last).
    /// One the group has already moves there. A folded group stays folded. Returns whether there
    /// is such a group.
    pub(crate) fn add_to_folder_group(
        &mut self,
        group: usize,
        at: usize,
        folders: &[PathBuf],
    ) -> bool {
        let Some(group) = (self.folder_groups.as_mut()).and_then(|groups| groups.get_mut(group))
        else {
            return false;
        };
        let mut at = at.min(group.items.len());
        for folder in folders {
            if let Some(from) = group.items.iter().position(|p| p == folder) {
                group.items.remove(from);
                at -= usize::from(from < at);
            }
            group.items.insert(at, folder.clone());
            at += 1;
        }
        true
    }

    /// Takes the folder at `path` out of the group called `name`. Where it was in it.
    pub(crate) fn take_from_folder_group(&mut self, name: &str, path: &Path) -> Option<usize> {
        let group = self.folder_group_mut(name)?;
        let at = group.items.iter().position(|p| p == path)?;
        group.items.remove(at);
        Some(at)
    }

    /// Moves the row of `path` in the group called `from` to place `at` of group `to`, counted
    /// with the row still where it was. A group that has the folder already keeps one row of it.
    pub(crate) fn move_in_folder_groups(&mut self, path: &Path, from: &str, to: usize, at: usize) {
        if to >= self.groups_of_folders().len() {
            return;
        }
        // In its own group, adding it again moves it.
        if self.folder_group_named(from) != Some(to)
            && self.take_from_folder_group(from, path).is_none()
        {
            return;
        }
        self.add_to_folder_group(to, at, &[path.to_path_buf()]);
    }

    /// Where the keyboard moves row `at` of group `group`: within the group, and past its ends
    /// into the open group beside it. `None` when it stays.
    pub(crate) fn folder_key_slot(&self, group: usize, at: usize, to: KeyMove) -> Option<PinSlot> {
        let groups = self.groups_of_folders();
        let count = groups.get(group)?.items.len();
        if let Some(place) = crate::key_reorder::target(at, count, to) {
            // Counted with the row still there: behind the one it goes past.
            let at = place + usize::from(place > at);
            return Some(PinSlot::Group { group, at });
        }
        let open = |ix: &usize| !groups[*ix].collapsed;
        match to {
            KeyMove::Earlier | KeyMove::Above => Some(PinSlot::Group {
                group: (0..group).rev().find(open)?,
                at: usize::MAX,
            }),
            KeyMove::Later | KeyMove::Below => Some(PinSlot::Group {
                group: (group + 1..groups.len()).find(open)?,
                at: 0,
            }),
            KeyMove::First | KeyMove::Last => None,
        }
    }

    /// Folders were renamed or moved: their rows go on to the new paths, one row for each folder
    /// in a group.
    pub(super) fn follow_renames_in_groups(&mut self, renames: &crate::workspace::Renames) {
        for group in self.folder_groups.iter_mut().flatten() {
            let mut moved = false;
            for path in &mut group.items {
                if let Some(new) = renames.rebased(path) {
                    *path = new;
                    moved = true;
                }
            }
            if moved {
                once_each(&mut group.items);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(name: &str) -> PathBuf {
        PathBuf::from(format!(r"C:\{name}"))
    }

    fn paths(names: &str) -> Vec<PathBuf> {
        names.split_whitespace().map(p).collect()
    }

    fn group(name: &str, items: &str) -> FavoriteGroup {
        FavoriteGroup {
            name: name.to_owned(),
            items: paths(items),
            ..FavoriteGroup::default()
        }
    }

    /// `a b` in "Cloud" and `b c d` in "Work": `b` is in both.
    fn grouped() -> Settings {
        Settings {
            folder_groups: Some(vec![group("Cloud", "a b"), group("Work", "b c d")]),
            ..Settings::default()
        }
    }

    fn items(s: &Settings, group: usize) -> Vec<PathBuf> {
        s.groups_of_folders()[group].items.clone()
    }

    #[test]
    fn a_folder_can_be_in_several_groups() {
        let mut s = grouped();
        assert!(s.add_to_folder_group(0, usize::MAX, &paths("c")));
        assert_eq!(items(&s, 0), paths("a b c"));
        assert_eq!(items(&s, 1), paths("b c d"), "the other row stays");
        assert_eq!(s.take_from_folder_group("work", &p("c")), Some(1));
        assert_eq!(items(&s, 0), paths("a b c"));
        assert_eq!(items(&s, 1), paths("b d"));
        assert!(!s.add_to_folder_group(7, 0, &paths("c")));
    }

    #[test]
    fn a_group_has_a_folder_once() {
        let mut s = grouped();
        s.add_to_folder_group(1, usize::MAX, &paths("b"));
        assert_eq!(items(&s, 1), paths("c d b"), "it moves");
        s.add_to_folder_group(1, 1, &paths("x b"));
        assert_eq!(items(&s, 1), paths("c x b d"));
    }

    #[test]
    fn rows_move_within_and_between_groups() {
        let mut s = grouped();
        s.move_in_folder_groups(&p("b"), "Work", 1, 2);
        assert_eq!(items(&s, 1), paths("c b d"));
        s.move_in_folder_groups(&p("d"), "Work", 0, 1);
        assert_eq!(items(&s, 0), paths("a d b"));
        assert_eq!(items(&s, 1), paths("c b"));
        // Onto a group that has the folder: one row of it, where it was put.
        s.move_in_folder_groups(&p("b"), "Work", 0, 0);
        assert_eq!(items(&s, 0), paths("b a d"));
        assert_eq!(items(&s, 1), paths("c"));
        // Gone meanwhile, in another window.
        s.move_in_folder_groups(&p("z"), "Work", 0, 0);
        assert_eq!(items(&s, 0), paths("b a d"));
    }

    #[test]
    fn the_keyboard_goes_on_into_the_group_beside() {
        let mut s = grouped();
        let at = |group, at| Some(PinSlot::Group { group, at });
        assert_eq!(s.folder_key_slot(1, 0, KeyMove::Later), at(1, 2));
        assert_eq!(s.folder_key_slot(1, 2, KeyMove::Earlier), at(1, 1));
        assert_eq!(s.folder_key_slot(0, 1, KeyMove::Later), at(1, 0));
        assert_eq!(s.folder_key_slot(1, 0, KeyMove::Earlier), at(0, usize::MAX));
        assert_eq!(s.folder_key_slot(1, 2, KeyMove::Later), None);
        s.toggle_folder_group("Cloud");
        assert_eq!(s.folder_key_slot(1, 0, KeyMove::Earlier), None, "folded");
    }

    #[test]
    fn groups_are_made_named_moved_and_put_back() {
        let mut s = grouped();
        assert_eq!(s.add_folder_group("work"), "work 2");
        assert!(items(&s, 2).is_empty());
        assert_eq!(
            s.rename_folder_group("work 2", " cloud ").as_deref(),
            Some("cloud 2")
        );
        assert_eq!(
            s.rename_folder_group("cloud 2", "  ").as_deref(),
            Some("cloud 2")
        );
        s.move_folder_group("cloud 2", 0);
        assert_eq!(s.groups_of_folders()[0].name, "cloud 2");
        s.move_folder_group("Cloud", usize::MAX);
        assert_eq!(s.groups_of_folders()[2].name, "Cloud");
        let before = s.clone();
        let taken = s.remove_folder_group("Work").expect("a group");
        assert_eq!(s.groups_of_folders().len(), 2);
        s.put_back_folder_group(&taken);
        assert_eq!(s, before);
    }

    #[test]
    fn the_first_start_keeps_every_folder_of_the_list() {
        let mut s = Settings {
            favorites: Some(paths("tile")),
            pinned: paths("a tool.exe b c d"),
            favorite_files: paths("tool.exe"),
            favorite_groups: vec![group("Work", "c d")],
            ..Settings::default()
        };
        s.start_folder_groups("Old");
        assert_eq!(s.favorites, Some(paths("tile")));
        assert_eq!(s.pinned, paths("tool.exe"));
        assert!(s.favorite_groups.is_empty());
        let old = FavoriteGroup {
            collapsed: true,
            ..group("Old", "a b")
        };
        assert_eq!(s.groups_of_folders(), [group("Work", "c d"), old]);
        // Once only: what is pinned since stays where it is.
        s.pinned = paths("n");
        s.start_folder_groups("Old");
        assert_eq!(s.pinned, paths("n"));
        // With nothing listed there is nothing to keep.
        let mut new = Settings::default();
        new.start_folder_groups("Old");
        assert_eq!(new.folder_groups, Some(Vec::new()));
    }

    #[test]
    fn the_groups_are_written_and_read_back() {
        let written = serde_json::to_vec(&grouped()).expect("json");
        let read: Settings = serde_json::from_slice(&written).expect("settings");
        assert_eq!(read.folder_groups, grouped().folder_groups);
        let none = serde_json::to_value(Settings::default()).expect("json");
        assert!(none.get("folder_groups").is_none());
        let mut twice = Settings {
            folder_groups: Some(vec![group("A", "x y x"), group("a", "")]),
            ..Settings::default()
        };
        twice.check_folder_groups();
        assert_eq!(items(&twice, 0), paths("x y"));
        assert_eq!(twice.groups_of_folders()[1].name, "a 2");
    }
}
