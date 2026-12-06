//! The licences that travel inside the program: RustMusic's own (MIT) and the one of its
//! interface font, Inter (SIL Open Font License 1.1). The releases are single files with
//! nothing beside them, so `rustmusic --licences` prints both and the settings show them.

/// RustMusic's licence, the `LICENSE` file of the repository.
pub const PROJECT: &str = include_str!("../../../LICENSE");
/// The licence of the Inter font, which is built into the program.
pub const FONT: &str = include_str!("../../../assets/fonts/Inter-LICENSE.txt");
/// Flacora is incorporated as a library for the download center.
pub const FLACORA: &str = include_str!("../../../assets/Flacora-LICENSE.txt");

/// The heading over RustMusic's licence.
pub const PROJECT_HEADING: &str = "RustMusic";
/// The heading over the font's licence.
pub const FONT_HEADING: &str = "Inter, the interface font";
/// The heading over Flacora's licence.
pub const FLACORA_HEADING: &str = "Flacora, the download center";

/// Both licences, as `rustmusic --licences` prints them.
pub fn text() -> String {
    format!(
        "{PROJECT_HEADING}\n\n{}\n\n\n{FONT_HEADING}\n\n{}\n\n\n{FLACORA_HEADING}\n\n{}\n",
        PROJECT.trim_end(),
        FONT.trim_end(),
        FLACORA.trim_end()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_licences_are_built_in() {
        assert!(PROJECT.starts_with("MIT License"));
        assert!(FONT.contains("SIL OPEN FONT LICENSE Version 1.1"));
        let text = text();
        assert!(text.contains(PROJECT.trim_end()));
        assert!(text.contains(FONT.trim_end()));
        assert!(text.find("MIT License") < text.find("SIL OPEN FONT LICENSE"));
    }
}
