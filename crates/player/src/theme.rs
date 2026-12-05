//! The look of the player: a calm dark theme (and a light one), generous spacing and one warm
//! accent colour taken from the icon.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Vec2, Visuals,
};

use crate::settings::Theme;

/// The colours of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    /// Behind everything.
    pub background: Color32,
    /// The sidebar and the player bar.
    pub surface: Color32,
    /// Cards, rows under the pointer, fields.
    pub raised: Color32,
    /// A selected row.
    pub selected: Color32,
    pub text: Color32,
    pub weak_text: Color32,
    /// Text that cannot be acted on (unplayable tracks).
    pub faint_text: Color32,
    pub accent: Color32,
    /// Text on the accent colour.
    pub on_accent: Color32,
    pub separator: Color32,
    pub placeholder: Color32,
    pub warning: Color32,
}

impl Palette {
    pub const DARK: Self = Self {
        background: Color32::from_rgb(0x14, 0x16, 0x1a),
        surface: Color32::from_rgb(0x0e, 0x10, 0x13),
        raised: Color32::from_rgb(0x20, 0x23, 0x2a),
        selected: Color32::from_rgb(0x2c, 0x2a, 0x2e),
        text: Color32::from_rgb(0xe8, 0xe6, 0xe3),
        weak_text: Color32::from_rgb(0xa3, 0xa6, 0xad),
        faint_text: Color32::from_rgb(0x6b, 0x6f, 0x78),
        accent: Color32::from_rgb(0xee, 0x8b, 0x5e),
        on_accent: Color32::from_rgb(0x1b, 0x13, 0x10),
        separator: Color32::from_rgb(0x26, 0x29, 0x30),
        placeholder: Color32::from_rgb(0x2a, 0x2d, 0x35),
        warning: Color32::from_rgb(0xf0, 0xb4, 0x5a),
    };

    pub const LIGHT: Self = Self {
        background: Color32::from_rgb(0xf7, 0xf5, 0xf2),
        surface: Color32::from_rgb(0xec, 0xe9, 0xe4),
        raised: Color32::from_rgb(0xff, 0xff, 0xff),
        selected: Color32::from_rgb(0xf6, 0xe0, 0xd4),
        text: Color32::from_rgb(0x1f, 0x1d, 0x1b),
        weak_text: Color32::from_rgb(0x5f, 0x5b, 0x57),
        faint_text: Color32::from_rgb(0x9a, 0x95, 0x8f),
        accent: Color32::from_rgb(0xb8, 0x53, 0x2a),
        on_accent: Color32::from_rgb(0xff, 0xff, 0xff),
        separator: Color32::from_rgb(0xdd, 0xd8, 0xd1),
        placeholder: Color32::from_rgb(0xdf, 0xda, 0xd3),
        warning: Color32::from_rgb(0xa8, 0x5a, 0x00),
    };

    pub fn of(theme: Theme) -> Self {
        match theme {
            Theme::Dark => Self::DARK,
            Theme::Light => Self::LIGHT,
        }
    }
}

/// Space around the content of the pages.
pub const PAGE_MARGIN: i8 = 24;
/// Rounding of cards and covers.
pub const CARD_RADIUS: u8 = 10;

fn visuals(theme: Theme) -> Visuals {
    let palette = Palette::of(theme);
    let mut visuals = match theme {
        Theme::Dark => Visuals::dark(),
        Theme::Light => Visuals::light(),
    };
    visuals.panel_fill = palette.background;
    visuals.window_fill = palette.raised;
    visuals.window_stroke = Stroke::new(1.0, palette.separator);
    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.extreme_bg_color = palette.raised;
    visuals.faint_bg_color = palette.surface;
    visuals.text_edit_bg_color = Some(palette.raised);
    visuals.hyperlink_color = palette.accent;
    visuals.override_text_color = Some(palette.text);
    visuals.weak_text_color = Some(palette.weak_text);
    visuals.selection.bg_fill = palette.accent.gamma_multiply(0.35);
    visuals.selection.stroke = Stroke::new(1.0, palette.accent);
    visuals.warn_fg_color = palette.warning;
    visuals.slider_trailing_fill = true;

    let radius = CornerRadius::same(8);
    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.separator);
    widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text);
    for (state, fill) in [
        (&mut widgets.inactive, palette.raised),
        (&mut widgets.hovered, palette.selected),
        (&mut widgets.active, palette.selected),
        (&mut widgets.open, palette.raised),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.corner_radius = radius;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.5, palette.text);
        state.expansion = 0.0;
    }
    widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent.gamma_multiply(0.6));
    widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals
}

/// Applies both themes to the context and selects `theme`.
pub fn apply(ctx: &egui::Context, theme: Theme) {
    ctx.set_visuals_of(egui::Theme::Dark, visuals(Theme::Dark));
    ctx.set_visuals_of(egui::Theme::Light, visuals(Theme::Light));
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (
                TextStyle::Small,
                FontId::new(12.0, FontFamily::Proportional),
            ),
            (TextStyle::Body, FontId::new(14.5, FontFamily::Proportional)),
            (
                TextStyle::Button,
                FontId::new(14.5, FontFamily::Proportional),
            ),
            (
                TextStyle::Heading,
                FontId::new(26.0, FontFamily::Proportional),
            ),
            (
                TextStyle::Monospace,
                FontId::new(13.0, FontFamily::Monospace),
            ),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(10.0, 8.0);
        style.spacing.button_padding = Vec2::new(14.0, 7.0);
        style.spacing.interact_size.y = 30.0;
        style.spacing.window_margin = Margin::same(20);
        style.spacing.slider_rail_height = 4.0;
        style.interaction.selectable_labels = false;
    });
    ctx.set_theme(match theme {
        Theme::Dark => egui::Theme::Dark,
        Theme::Light => egui::Theme::Light,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relative luminance of a colour (WCAG).
    fn luminance(colour: Color32) -> f64 {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(colour.r()) + 0.7152 * channel(colour.g()) + 0.0722 * channel(colour.b())
    }

    fn contrast(a: Color32, b: Color32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn text_is_readable_in_both_themes() {
        for palette in [Palette::DARK, Palette::LIGHT] {
            assert!(contrast(palette.text, palette.background) >= 7.0);
            assert!(contrast(palette.text, palette.raised) >= 7.0);
            assert!(contrast(palette.weak_text, palette.background) >= 4.5);
            assert!(contrast(palette.weak_text, palette.surface) >= 4.5);
            assert!(contrast(palette.on_accent, palette.accent) >= 4.5);
            assert!(contrast(palette.accent, palette.background) >= 3.0);
        }
    }
}
