// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Writes every state icon for one theme as PNG files, for visual review:
//! `cargo run -p telltale-theme --example render_icons -- <out-dir> [theme] [size]`.

use std::path::PathBuf;

use telltale_theme::{IconState, IconStyle, palette, render};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let out = PathBuf::from(
        args.next()
            .ok_or("usage: render_icons <out-dir> [theme] [size]")?,
    );
    let theme = args.next().unwrap_or_else(|| "steelbore".to_owned());
    let size: u32 = args.next().map_or(Ok(48), |s| s.parse())?;
    let p = palette(&theme).ok_or("unknown theme")?;
    std::fs::create_dir_all(&out)?;
    for (state, name) in [
        (IconState::Wayland, "wayland"),
        (IconState::WaylandXwayland, "wayland_xwayland"),
        (IconState::X11, "x11"),
        (IconState::Unknown, "unknown"),
    ] {
        for (style, style_name) in [
            (IconStyle::Color, "color"),
            (IconStyle::Symbolic, "symbolic"),
            (IconStyle::Mono, "mono"),
        ] {
            let image = render(state, style, p, size).ok_or("zero size")?;
            let rgba: Vec<u8> = image
                .argb
                .chunks(4)
                .flat_map(|c| [c[1], c[2], c[3], c[0]])
                .collect();
            let mut pixmap = tiny_skia::Pixmap::new(size, size).ok_or("zero size")?;
            for (dst, src) in pixmap.pixels_mut().iter_mut().zip(rgba.chunks(4)) {
                let color = tiny_skia::ColorU8::from_rgba(src[0], src[1], src[2], src[3]);
                *dst = color.premultiply();
            }
            pixmap.save_png(out.join(format!("{theme}-{name}-{style_name}.png")))?;
        }
    }
    Ok(())
}
