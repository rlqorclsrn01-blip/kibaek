// Copyright (C) 2026 Koimsurai
// SPDX-License-Identifier: AGPL-3.0-only
// Additional terms under section 7 of the license: see NOTICE.

// How this personal copy of Arke gets its own name, kibaek, into the interface texts. Included by
// `build.rs`, which packs the texts, and by the tests of `src/texts.rs`.

/// The texts that are about the original Arke, not about this copy: they keep its name.
const ABOUT_ARKE: &[&str] = &[
    "settings.star_on_github",
    "whats_new.star",
    "settings.service_from_config",
    "update.repository",
];

/// `text` with this copy's name, kibaek, for Arke's. The locale files keep the original's name, so
/// its later versions still merge. Korean particles follow the name's last sound: "Arke" ends in a
/// vowel, "kibaek" in a consonant.
fn renamed(key: &str, language: &str, text: &str) -> String {
    if ABOUT_ARKE.contains(&key) {
        return text.to_owned();
    }
    let mut text = text.to_owned();
    if language == "ko" {
        for (vowel, consonant) in [("를", "을"), ("가", "이"), ("는", "은"), ("로", "으로")] {
            text = text.replace(&format!("Arke{vowel}"), &format!("kibaek{consonant}"));
        }
    }
    text.replace("Arke", "kibaek")
        .replace("arke.exe", "kibaek.exe")
}
