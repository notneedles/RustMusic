//! A folder chooser drawn inside the window: pure Rust, the same on every system, and no GTK
//! needed on Linux. Folders are listed on a background thread.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

use eframe::egui::{self, Key, Ui, vec2};
use rustmusic_core::text::comparable;

use crate::widgets::{self, Icon, IconLook};

/// Most sub-folders listed.
const MAX_ENTRIES: usize = 5000;

/// What the listener did with the chooser this frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PickerOutcome {
    /// Still choosing.
    Open,
    Chosen(PathBuf),
    Cancelled,
}

enum Listing {
    Loading(Receiver<Result<Vec<(String, PathBuf)>, String>>),
    Ready(Vec<(String, PathBuf)>),
    Failed(String),
}

/// The folder chooser.
pub struct FolderPicker {
    current: PathBuf,
    path_text: String,
    listing: Listing,
    places: Vec<(&'static str, PathBuf)>,
    ctx: egui::Context,
}

impl FolderPicker {
    /// Opens the chooser at `start`, or else in the music or home folder.
    pub fn new(ctx: &egui::Context, start: Option<&Path>) -> Self {
        let user = directories::UserDirs::new();
        let home = user.as_ref().map(|dirs| dirs.home_dir().to_path_buf());
        let music = user
            .as_ref()
            .and_then(|dirs| dirs.audio_dir())
            .map(Path::to_path_buf);
        let mut places = Vec::new();
        if let Some(home) = &home {
            places.push(("Home", home.clone()));
        }
        if let Some(music) = &music {
            places.push(("Music", music.clone()));
        }
        if cfg!(windows) {
            places.push(("C:", PathBuf::from("C:\\")));
        } else {
            places.push(("Computer", PathBuf::from("/")));
        }
        let start = start
            .filter(|path| path.is_dir())
            .map(Path::to_path_buf)
            .or(music.filter(|path| path.is_dir()))
            .or(home)
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut picker = Self {
            current: PathBuf::new(),
            path_text: String::new(),
            listing: Listing::Ready(Vec::new()),
            places,
            ctx: ctx.clone(),
        };
        picker.open(start);
        picker
    }

    /// The folder shown.
    pub fn current(&self) -> &Path {
        &self.current
    }

    fn open(&mut self, folder: PathBuf) {
        let folder = dunce::canonicalize(&folder).unwrap_or(folder);
        self.path_text = folder.to_string_lossy().into_owned();
        self.current = folder.clone();
        let (sender, receiver) = mpsc::channel();
        let ctx = self.ctx.clone();
        let spawned = std::thread::Builder::new()
            .name("rustmusic-folders".to_owned())
            .spawn(move || {
                let _ = sender.send(list_folders(&folder));
                ctx.request_repaint();
            });
        self.listing = match spawned {
            Ok(_) => Listing::Loading(receiver),
            Err(error) => Listing::Failed(format!("The folder could not be listed: {error}")),
        };
    }

    fn poll(&mut self) {
        if let Listing::Loading(receiver) = &self.listing
            && let Ok(result) = receiver.try_recv()
        {
            self.listing = match result {
                Ok(entries) => Listing::Ready(entries),
                Err(message) => Listing::Failed(message),
            };
        }
    }

    /// Draws the chooser as a modal window.
    pub fn show(&mut self, ctx: &egui::Context) -> PickerOutcome {
        self.poll();
        let mut outcome = PickerOutcome::Open;
        let mut go_to: Option<PathBuf> = None;
        let palette_frame = egui::Frame::popup(&ctx.global_style())
            .inner_margin(egui::Margin::same(22))
            .corner_radius(egui::CornerRadius::same(14));
        let modal = egui::Modal::new(egui::Id::unique("folder-picker"))
            .frame(palette_frame)
            .show(ctx, |ui| {
                ui.set_width(580.0);
                let palette = widgets::palette(ui);
                ui.label(
                    egui::RichText::new("Choose your music folder")
                        .size(21.0)
                        .strong(),
                );
                ui.label(
                    egui::RichText::new(
                        "Pick the folder that holds your music; sub-folders are included.",
                    )
                    .color(palette.weak_text),
                );
                ui.add_space(8.0);

                ui.horizontal(|ui| {
                    let up = self.current.parent().map(Path::to_path_buf);
                    ui.add_enabled_ui(up.is_some(), |ui| {
                        if widgets::icon_button(
                            ui,
                            Icon::Up,
                            "Parent folder",
                            30.0,
                            IconLook::Plain,
                        )
                        .clicked()
                        {
                            go_to = up.clone();
                        }
                    });
                    let field = ui.add(
                        egui::TextEdit::singleline(&mut self.path_text)
                            .desired_width(ui.available_width())
                            .hint_text("Folder path"),
                    );
                    if field.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                        go_to = Some(PathBuf::from(self.path_text.trim()));
                    }
                });

                ui.horizontal(|ui| {
                    for (name, path) in &self.places {
                        if ui.small_button(*name).clicked() {
                            go_to = Some(path.clone());
                        }
                    }
                });
                ui.add_space(4.0);

                let list_frame = egui::Frame::new()
                    .fill(palette.surface)
                    .corner_radius(egui::CornerRadius::same(10))
                    .inner_margin(egui::Margin::same(6));
                list_frame.show(ui, |ui| {
                    ui.set_min_height(280.0);
                    egui::ScrollArea::vertical()
                        .id_salt("folder-list")
                        .max_height(280.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| match &self.listing {
                            Listing::Loading(_) => {
                                ui.label(
                                    egui::RichText::new("Reading the folder…")
                                        .color(palette.weak_text),
                                );
                            }
                            Listing::Failed(message) => {
                                ui.label(egui::RichText::new(message).color(palette.warning));
                            }
                            Listing::Ready(entries) if entries.is_empty() => {
                                ui.label(
                                    egui::RichText::new("No sub-folders here.")
                                        .color(palette.weak_text),
                                );
                            }
                            Listing::Ready(entries) => {
                                for (name, path) in entries {
                                    if folder_row(ui, name).clicked() {
                                        go_to = Some(path.clone());
                                    }
                                }
                            }
                        });
                });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.label(
                        egui::RichText::new(self.current.to_string_lossy())
                            .color(palette.weak_text)
                            .small(),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if widgets::accent_button(ui, "Use this folder").clicked() {
                            outcome = PickerOutcome::Chosen(self.current.clone());
                        }
                        if ui.button("Cancel").clicked() {
                            outcome = PickerOutcome::Cancelled;
                        }
                    });
                });
            });
        if modal.should_close() && outcome == PickerOutcome::Open {
            outcome = PickerOutcome::Cancelled;
        }
        if let Some(folder) = go_to {
            self.open(folder);
        }
        outcome
    }
}

fn folder_row(ui: &mut Ui, name: &str) -> egui::Response {
    let palette = widgets::palette(ui);
    let (rect, response) = widgets::row(ui, 32.0, name, false);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let icon = egui::Rect::from_min_size(rect.left_top() + vec2(10.0, 7.0), vec2(18.0, 18.0));
        widgets::paint_icon(
            painter,
            icon,
            Icon::Folder,
            palette.accent.gamma_multiply(0.85),
        );
        widgets::paint_line(
            painter,
            rect.left_top() + vec2(38.0, 8.0),
            name,
            egui::FontId::proportional(14.5),
            palette.text,
            rect.width() - 48.0,
        );
    }
    response
}

/// The visible sub-folders of `folder`, sorted by name without case.
pub fn list_folders(folder: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    let entries = std::fs::read_dir(folder)
        .map_err(|error| format!("This folder cannot be opened: {error}"))?;
    let mut folders: Vec<(String, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.path().is_dir())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            (!name.starts_with('.')).then(|| (name, entry.path()))
        })
        .take(MAX_ENTRIES)
        .collect();
    folders.sort_by_cached_key(|(name, _)| comparable(name));
    Ok(folders)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_folders_are_listed_by_name_without_hidden_ones() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["beta", "Alpha", ".hidden", "gamma"] {
            std::fs::create_dir(dir.path().join(name)).unwrap();
        }
        std::fs::write(dir.path().join("file.txt"), b"x").unwrap();
        let names: Vec<String> = list_folders(dir.path())
            .unwrap()
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["Alpha", "beta", "gamma"]);
        assert!(list_folders(&dir.path().join("missing")).is_err());
    }
}
