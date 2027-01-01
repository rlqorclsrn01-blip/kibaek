// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

//! The list density as a scale of row heights, a mark for each pixel: in Settings › Appearance
//! and in the view options flyout. The densities are the long marks, with their names above.

use std::borrow::Cow;
use std::cell::Cell;
use std::rc::Rc;

use gpui::{App, Div, Window, div, prelude::*, relative};

use crate::settings::SettingsStore;
use crate::slider::{Ticks, stepped, track_inset};
use crate::theme::{self, DENSITY_ROWS};

/// The heights offered, px at 100%. A name's line still fits the lowest.
pub(crate) const LOWEST: u8 = 18;
pub(crate) const HIGHEST: u8 = 44;

/// The marks of the densities, counted from [`LOWEST`].
const MARKS: [u8; 3] = [
    DENSITY_ROWS[0] - LOWEST,
    DENSITY_ROWS[1] - LOWEST,
    DENSITY_ROWS[2] - LOWEST,
];

/// The scale's width in Settings.
pub(crate) fn scale_w() -> gpui::Pixels {
    theme::width_for_text(300.)
}

fn fraction(px: u8) -> f32 {
    f32::from(px.clamp(LOWEST, HIGHEST) - LOWEST) / f32::from(HIGHEST - LOWEST)
}

fn from_fraction(fraction: f32) -> u8 {
    // 0 to 1 in, so at most the number of steps out: the cast can't truncate.
    LOWEST + (fraction.clamp(0., 1.) * f32::from(HIGHEST - LOWEST)).round() as u8
}

fn names() -> [Cow<'static, str>; 3] {
    [
        t!("density.compact"),
        t!("density.standard"),
        t!("density.comfortable"),
    ]
}

/// `px` in words: "26 px", with a density's name where it is one's.
pub(crate) fn label(px: u8) -> Cow<'static, str> {
    let density = DENSITY_ROWS.iter().position(|row| *row == px);
    Cow::Owned(match density {
        Some(ix) => format!("{px} px · {}", names()[ix]),
        None => format!("{px} px"),
    })
}

/// Where `key` takes the height from `px`, as on a Windows slider; `None` for other keys.
pub(crate) fn key_step(key: &str, px: u8) -> Option<u8> {
    Some(match key {
        "left" | "down" => px.saturating_sub(1).clamp(LOWEST, HIGHEST),
        "right" | "up" => px.saturating_add(1).clamp(LOWEST, HIGHEST),
        "pagedown" => px.saturating_sub(5).clamp(LOWEST, HIGHEST),
        "pageup" => px.saturating_add(5).clamp(LOWEST, HIGHEST),
        "home" => LOWEST,
        "end" => HIGHEST,
        _ => return None,
    })
}

/// Sets the height, only when it changes: the slider reports every move.
pub(crate) fn pick(px: u8, cx: &mut App) {
    let settings = SettingsStore::global(cx);
    if settings.read(cx).settings.row_height() != px {
        settings.update(cx, |s, cx| s.update(|st| st.set_row_height(px), cx));
    }
}

/// The scale at `px`, as wide as its box: press or drag to pick, the lists follow at once.
pub(crate) fn scale(px: u8, dragging: Rc<Cell<bool>>) -> Div {
    let mut above = div()
        .relative()
        .mx(track_inset())
        .h(theme::s_16())
        .text_size(theme::fs_12())
        .text_color(theme::text_muted());
    let w = theme::width_for_text(100.);
    for (name, row) in names().into_iter().zip(DENSITY_ROWS) {
        above = above.child(
            div()
                .absolute()
                .top_0()
                .left(relative(fraction(row)))
                .ml(-w / 2.)
                .w(w)
                .flex()
                .justify_center()
                .whitespace_nowrap()
                .when(row == px, |d| d.text_color(theme::text()))
                .child(name.into_owned()),
        );
    }
    let ticks = Ticks {
        steps: HIGHEST - LOWEST,
        major: &MARKS,
    };
    div().flex().flex_col().child(above).child(
        stepped(
            fraction(px),
            ticks,
            dragging,
            Rc::new(|at: f32, _: &mut Window, cx: &mut App| pick(from_fraction(at), cx)),
        )
        .w_full(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mark_is_a_height_of_its_own() {
        for px in LOWEST..=HIGHEST {
            assert_eq!(from_fraction(fraction(px)), px);
        }
        assert_eq!(key_step("left", LOWEST), Some(LOWEST));
        assert_eq!(key_step("right", 26), Some(27));
        assert_eq!(key_step("end", 26), Some(HIGHEST));
        assert_eq!(key_step("a", 26), None);
    }
}
