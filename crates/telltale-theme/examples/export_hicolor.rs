// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes the state and application icons into a `hicolor` icon-theme tree
//! for packaging (TLT-SRS-106):
//! `cargo run --release -p telltale-theme --example export_hicolor -- <share>/icons/hicolor`.
//!
//! A build-time tool: the `telltale` binary itself never writes a file
//! (TLT-SRS-075). Icons use the default theme (Steelbore Modern).

use std::path::Path;

use telltale_theme::{DEFAULT_THEME, IconState, IconStyle, SIZES, palette, render};

fn write_png(path: &Path, state: IconState, size: u32) -> Result<(), Box<dyn std::error::Error>> {
    let p = palette(DEFAULT_THEME).ok_or("default theme missing")?;
    let image = render(state, IconStyle::Color, p, size).ok_or("zero size")?;
    let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("zero size")?;
    for (dst, src) in pixmap.pixels_mut().iter_mut().zip(image.argb.chunks(4)) {
        *dst = tiny_skia::ColorU8::from_rgba(src[1], src[2], src[3], src[0]).premultiply();
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    pixmap.save_png(path)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::args()
        .nth(1)
        .ok_or("usage: export_hicolor <hicolor-dir>")?;
    let root = Path::new(&root);
    for size in SIZES {
        let dir = root.join(format!("{size}x{size}"));
        for (state, name) in [
            (IconState::Wayland, "wayland"),
            (IconState::WaylandXwayland, "wayland-xwayland"),
            (IconState::X11, "x11"),
            (IconState::Unknown, "unknown"),
        ] {
            write_png(
                &dir.join(format!("status/telltale-{name}.png")),
                state,
                size,
            )?;
        }
        write_png(
            &dir.join("apps/telltale.png"),
            IconState::WaylandXwayland,
            size,
        )?;
    }
    Ok(())
}
