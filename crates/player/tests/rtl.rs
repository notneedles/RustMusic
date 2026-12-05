//! Right-to-left names, laid out by egui itself with real Hebrew and Arabic fonts: the glyphs
//! must land where a reader expects them.
//!
//! The fonts are the Noto fonts of the `fonts-noto-core` package, which CI installs. Without
//! them the test fails (it does not skip), so that a missing font cannot hide a regression.
//! It only runs on Linux, where the workflows install those fonts; the layout code it checks
//! is the same on every system.

#![cfg(target_os = "linux")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eframe::egui::epaint::text::{
    FontData, FontDefinitions, FontFamily, FontId, Fonts, TextOptions,
};
use eframe::egui::{Color32, Galley};
use rustmusic_player::formats::visual_order;

const FONT_FOLDERS: &[&str] = &["/usr/share/fonts", "/usr/local/share/fonts"];

fn find_font(name: &str) -> Option<PathBuf> {
    fn walk(folder: &Path, name: &str) -> Option<PathBuf> {
        for entry in std::fs::read_dir(folder).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = walk(&path, name) {
                    return Some(found);
                }
            } else if path.file_name().is_some_and(|file| file == name) {
                return Some(path);
            }
        }
        None
    }
    FONT_FOLDERS
        .iter()
        .find_map(|folder| walk(Path::new(folder), name))
}

/// egui's default fonts, with Noto Sans Hebrew and Noto Sans Arabic as fallbacks.
fn fonts() -> Fonts {
    let mut definitions = FontDefinitions::default();
    for file in ["NotoSansHebrew-Regular.ttf", "NotoSansArabic-Regular.ttf"] {
        let path = find_font(file).unwrap_or_else(|| {
            panic!("{file} is missing: install the fonts-noto-core package to run this test")
        });
        let bytes = std::fs::read(&path).unwrap();
        definitions
            .font_data
            .insert(file.to_owned(), Arc::new(FontData::from_owned(bytes)));
        definitions
            .families
            .entry(FontFamily::Proportional)
            .or_default()
            .push(file.to_owned());
    }
    Fonts::new(TextOptions::default(), definitions)
}

/// Lays out a name the way the player draws it.
fn layout(fonts: &mut Fonts, name: &str) -> Arc<Galley> {
    fonts.with_pixels_per_point(1.0).layout_no_wrap(
        visual_order(name).into_owned(),
        FontId::proportional(20.0),
        Color32::WHITE,
    )
}

/// The visible characters from left to right (spaces and zero-width glyphs left out).
fn left_to_right(galley: &Galley) -> String {
    let mut glyphs: Vec<(f32, char)> = galley
        .rows
        .iter()
        .flat_map(|row| {
            row.row
                .glyphs
                .iter()
                .map(move |glyph| (row.pos.x + glyph.pos.x, glyph.chr, glyph.advance_width))
        })
        .filter(|(_, chr, width)| !chr.is_whitespace() && *width > 0.0)
        .map(|(x, chr, _)| (x, chr))
        .collect();
    glyphs.sort_by(|a, b| a.0.total_cmp(&b.0));
    glyphs.into_iter().map(|(_, chr)| chr).collect()
}

fn reversed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).rev().collect()
}

#[test]
fn a_hebrew_name_reads_from_right_to_left() {
    let mut fonts = fonts();
    let galley = layout(&mut fonts, "שירים מהים");
    // Read from the right: ש first, then the rest of שירים, then מהים.
    assert_eq!(left_to_right(&galley), reversed("שירים מהים"));
}

#[test]
fn an_arabic_name_reads_from_right_to_left() {
    let mut fonts = fonts();
    let galley = layout(&mut fonts, "سمير نجم");
    assert_eq!(left_to_right(&galley), reversed("سمير نجم"));
}

#[test]
fn digits_stay_left_to_right_inside_a_hebrew_name() {
    let mut fonts = fonts();
    let galley = layout(&mut fonts, "שיר 2012");
    // Visually: "2012" on the left, then רי ש from the right end.
    assert_eq!(left_to_right(&galley), format!("2012{}", reversed("שיר")));
}

#[test]
fn a_mixed_name_keeps_the_latin_part_on_the_left() {
    let mut fonts = fonts();
    let galley = layout(&mut fonts, "Sea Glass גלים");
    assert_eq!(
        left_to_right(&galley),
        format!("SeaGlass{}", reversed("גלים"))
    );
}

#[test]
fn latin_names_are_untouched() {
    let mut fonts = fonts();
    let galley = layout(&mut fonts, "Northern Lights");
    assert_eq!(left_to_right(&galley), "NorthernLights");
}
