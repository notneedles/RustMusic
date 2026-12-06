//! The Astryx theme is vendored from the local `astryx-rune` reference into `shared/`: presets,
//! fonts, tokens and the cached Rune Kit profiles. Flacora's own layout geometry is `FLACORA`,
//! whose shared groups come from Astryx's `LAYOUT`.

pub use super::flacora_metrics::FLACORA;
pub use super::shared::theme::{FONTS, Kit, kit};

pub const FOCUS_RING_WIDTH: f32 = FLACORA.focus.width;
pub const FOCUS_RING_OFFSET: f32 = FLACORA.focus.offset;
