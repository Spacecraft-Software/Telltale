// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Steelbore theme resolution and state-icon rendering for Telltale.
//!
//! - [`resolve`] picks the theme by the Standard §11.6 two-stage precedence
//!   (TLT-SRS-076). It is a pure function of the [`Sources`] the caller
//!   gathered, so every precedence rule is testable without I/O.
//! - [`render`] draws the four state icons on a tile filled with the theme's
//!   `background` token, so their contrast does not depend on the host
//!   panel's colour (TLT-SRS-077, TLT-SRS-078).
//!
//! Colour values come from the vendored `assets/steelbore.toml`, compiled
//! into tables by `build.rs`; none is written in source (TLT-SRS-079).

mod icon;
mod palette;
mod resolve;

pub use icon::{IconState, IconStyle, Image, SIZES, render};
pub use palette::{
    DEFAULT_THEME, ENV_VAR, MONO_THEME, Palette, REGISTERED_COUNT, Rgb, contrast,
    declaration_files, palette, registered_slugs,
};
pub use resolve::{Resolved, Sources, resolve};

// Rust guideline compliant 2026-05-18
