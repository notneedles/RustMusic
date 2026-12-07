//! The small things of Flacora's page: headings, notes, tags and the lines of its settings.

use std::path::Path;

use eframe::egui::{
    Align, Color32, CornerRadius, Label, Layout, Rect, RichText, Role, Sense, Ui, WidgetInfo, vec2,
};

use crate::theme::{Weight, font};
use crate::widgets;

/// The heading of a section, over a line that says what it is for.
pub(super) fn intro(ui: &mut Ui, title: &str, detail: &str) {
    widgets::section_heading(ui, title, None);
    let detail = RichText::new(detail)
        .size(13.5)
        .color(widgets::palette(ui).weak_text);
    ui.add(Label::new(detail).wrap());
    ui.add_space(12.0);
}

/// A small line of explanation.
pub(super) fn note(ui: &mut Ui, text: &str, colour: Color32) {
    ui.add(Label::new(RichText::new(text).size(13.0).color(colour)).wrap());
}

/// What a list says when it has nothing to show.
pub(super) fn empty_state(ui: &mut Ui, text: &str) {
    let palette = widgets::palette(ui);
    ui.add_space(44.0);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new(text).size(15.0).color(palette.weak_text));
    });
    ui.add_space(20.0);
}

/// A small rounded tag: the service a link is from.
pub(super) fn badge(ui: &mut Ui, text: &str) {
    let palette = widgets::palette(ui);
    let galley = ui.painter().layout_no_wrap(
        text.to_owned(),
        font(Weight::Medium, 12.5),
        palette.weak_text,
    );
    let size = vec2(galley.size().x + 18.0, widgets::SMALL_CONTROL_HEIGHT);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, text));
    let tag = Rect::from_center_size(rect.center(), vec2(size.x, 24.0));
    let painter = ui.painter();
    painter.rect_filled(tag, CornerRadius::same(7), palette.raised2);
    painter.galley(
        tag.center() - galley.size() / 2.0,
        galley,
        palette.weak_text,
    );
}

/// A folder's path on one line, cut when it does not fit.
pub(super) fn path_label(ui: &mut Ui, path: &Path, colour: Color32) {
    let text = RichText::new(path.display().to_string())
        .font(font(Weight::Medium, 14.5))
        .color(colour);
    ui.add(Label::new(text).truncate());
}

/// A setting on one line: its name at the left, its control at the right.
pub(super) fn setting_row(ui: &mut Ui, label: &str, control: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(widgets::SMALL_CONTROL_HEIGHT);
        ui.label(label);
        ui.with_layout(Layout::right_to_left(Align::Center), control);
    });
}

/// `count` with the right form of a word: "1 download", "3 downloads".
pub(super) fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_take_the_right_form_of_their_word() {
        assert_eq!(plural(1, "download", "downloads"), "1 download");
        assert_eq!(plural(4, "download", "downloads"), "4 downloads");
        assert_eq!(plural(0, "download", "downloads"), "0 downloads");
    }
}
