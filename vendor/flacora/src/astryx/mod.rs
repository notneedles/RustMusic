//! Astryx design components for Rune. Application state and business callbacks live in ui/.
//!
//! The design system (theme, components, Lucide glyphs, shared layout) is `shared/`, vendored
//! from the local `astryx-rune` reference that twitter-dl uses too; never edit it here (see its
//! VENDORED.md). This module adds Flacora's own layout metrics (`FLACORA`).
mod flacora_metrics;
mod shared;
pub mod theme;
pub use shared::*;
