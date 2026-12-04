// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Prints the detection for the current session as pretty JSON.
//!
//! A development aid until the `telltale session get` command exists (M2):
//! `cargo run -p telltale-core --example detect`.

use telltale_core::{SystemProbes, detect};

fn main() -> Result<(), serde_json::Error> {
    let detection = detect(&SystemProbes::new());
    println!("{}", serde_json::to_string_pretty(&detection)?);
    Ok(())
}

// Rust guideline compliant 2026-05-18
