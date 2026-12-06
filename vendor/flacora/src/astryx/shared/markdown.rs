//! Markdown in the preset's colours and heading family, built on Rune Kit's renderer. It needs
//! Rune Kit's `markdown` feature: an app that wants it declares
//! `markdown = ["rune-kit/markdown"]` under `[features]` and turns it on.
use super::Kit;

/// Markdown for `source`, styled from the preset: chain more of Rune Kit's [`Markdown`]
/// options on it, then `.build(k)`.
///
/// [`Markdown`]: rune_kit::Markdown
pub fn markdown(k: &Kit, source: impl Into<String>) -> rune_kit::Markdown {
    let style = rune_kit::MarkdownStyle::from_kit(k)
        .heading_font(1, k.heading)
        .heading_font(2, k.subheading)
        .heading_font(3, k.alert_heading)
        .heading_color(k.c.text_strong)
        .link(k.c.text_accent);
    rune_kit::Markdown::new(source).style(style)
}
