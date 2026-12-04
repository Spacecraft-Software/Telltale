// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The four state icons, drawn at run time for any theme.
//!
//! Each glyph has its own shape (W, X, ?, and W with an x badge), so colour
//! is never the only carrier of meaning (Standard §18.2.1, TLT-SRS-061).
//! Original artwork: the Wayland and X.Org logos are not used.

use tiny_skia::{
    Color, FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform,
};

use crate::palette::{Palette, Rgb};

/// Pixel sizes rendered for StatusNotifierItem `IconPixmap` and the
/// `hicolor` theme: the common panel sizes, so hosts never rescale.
pub const SIZES: [u32; 5] = [16, 22, 24, 32, 48];

/// Glyph stroke width as a fraction of the icon size. Thick enough to stay
/// legible at 16 px.
const STROKE: f32 = 0.11;

/// Corner radius of the tile as a fraction of the icon size.
const TILE_RADIUS: f32 = 0.2;

/// The session state an icon shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconState {
    /// W.
    Wayland,
    /// W with an x badge.
    WaylandXwayland,
    /// X.
    X11,
    /// ?.
    Unknown,
}

/// How the icon is coloured (TLT-SRS-080).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum IconStyle {
    /// Glyph in the state's role colour on a `background` tile.
    #[default]
    Color,
    /// Glyph in `foreground`, no tile, for hosts that expect symbolic icons.
    Symbolic,
    /// Glyph in `foreground` on a `background` tile, no state hues.
    Mono,
}

/// A rendered icon: ARGB32 in network byte order, as SNI `IconPixmap` wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `width × height` pixels, four bytes each: A, R, G, B.
    pub argb: Vec<u8>,
}

/// Renders `state` at `size` pixels with `palette` and `style`.
///
/// Returns `None` only for a zero `size`.
#[must_use]
pub fn render(state: IconState, style: IconStyle, palette: &Palette, size: u32) -> Option<Image> {
    let mut pixmap = Pixmap::new(size, size)?;
    #[expect(
        clippy::cast_precision_loss,
        reason = "icon sizes are at most a few hundred pixels"
    )]
    let s = size as f32;

    let colored = style == IconStyle::Color;
    if style != IconStyle::Symbolic {
        fill(
            &mut pixmap,
            rounded_square(s, TILE_RADIUS * s),
            palette.background,
        );
    }

    let glyph_colour = if colored {
        match state {
            IconState::Wayland | IconState::WaylandXwayland => palette.accent,
            IconState::X11 => palette.structure,
            IconState::Unknown => palette.foreground,
        }
    } else {
        palette.foreground
    };

    let stroke_width = STROKE * s;
    match state {
        IconState::Wayland => {
            stroke_lines(&mut pixmap, &w_shape(s, 0.0), glyph_colour, stroke_width);
        }
        IconState::WaylandXwayland => {
            // The W shifts up-left to make room for the badge.
            stroke_lines(
                &mut pixmap,
                &w_shape(s * 0.86, 0.0),
                glyph_colour,
                stroke_width * 0.9,
            );
            let badge = if colored {
                palette.warning
            } else {
                palette.foreground
            };
            badge_x(&mut pixmap, s, badge, palette.background);
        }
        IconState::X11 => stroke_lines(&mut pixmap, &x_shape(s), glyph_colour, stroke_width),
        IconState::Unknown => question(&mut pixmap, s, glyph_colour, stroke_width),
    }

    Some(Image {
        width: size,
        height: size,
        argb: to_argb(&pixmap),
    })
}

fn paint(colour: Rgb) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(colour.r, colour.g, colour.b, 255));
    paint.anti_alias = true;
    paint
}

fn fill(pixmap: &mut Pixmap, path: Option<tiny_skia::Path>, colour: Rgb) {
    if let Some(path) = path {
        pixmap.fill_path(
            &path,
            &paint(colour),
            FillRule::Winding,
            Transform::identity(),
            None,
        );
    }
}

fn rounded_square(s: f32, r: f32) -> Option<tiny_skia::Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(r, 0.0);
    pb.line_to(s - r, 0.0);
    pb.quad_to(s, 0.0, s, r);
    pb.line_to(s, s - r);
    pb.quad_to(s, s, s - r, s);
    pb.line_to(r, s);
    pb.quad_to(0.0, s, 0.0, s - r);
    pb.line_to(0.0, r);
    pb.quad_to(0.0, 0.0, r, 0.0);
    pb.close();
    pb.finish()
}

/// A W as a polyline, in an `s`-sized box offset by `o`.
fn w_shape(s: f32, o: f32) -> Vec<(f32, f32)> {
    [
        (0.18, 0.28),
        (0.33, 0.74),
        (0.5, 0.42),
        (0.67, 0.74),
        (0.82, 0.28),
    ]
    .iter()
    .map(|(x, y)| (o + x * s, o + y * s))
    .collect()
}

/// An X as two strokes, joined by a pen-up marker (`NaN`).
fn x_shape(s: f32) -> Vec<(f32, f32)> {
    vec![
        (0.28 * s, 0.28 * s),
        (0.72 * s, 0.72 * s),
        (f32::NAN, f32::NAN),
        (0.72 * s, 0.28 * s),
        (0.28 * s, 0.72 * s),
    ]
}

fn stroke_lines(pixmap: &mut Pixmap, points: &[(f32, f32)], colour: Rgb, width: f32) {
    let mut pb = PathBuilder::new();
    let mut pen_down = false;
    for &(x, y) in points {
        if x.is_nan() {
            pen_down = false;
        } else if pen_down {
            pb.line_to(x, y);
        } else {
            pb.move_to(x, y);
            pen_down = true;
        }
    }
    if let Some(path) = pb.finish() {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint(colour), &stroke, Transform::identity(), None);
    }
}

fn question(pixmap: &mut Pixmap, s: f32, colour: Rgb, width: f32) {
    let mut pb = PathBuilder::new();
    pb.move_to(0.34 * s, 0.36 * s);
    pb.cubic_to(0.34 * s, 0.17 * s, 0.66 * s, 0.17 * s, 0.66 * s, 0.36 * s);
    pb.cubic_to(0.66 * s, 0.50 * s, 0.5 * s, 0.50 * s, 0.5 * s, 0.62 * s);
    if let Some(path) = pb.finish() {
        let stroke = Stroke {
            width,
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Stroke::default()
        };
        pixmap.stroke_path(&path, &paint(colour), &stroke, Transform::identity(), None);
    }
    fill(
        pixmap,
        PathBuilder::from_circle(0.5 * s, 0.80 * s, 0.075 * s),
        colour,
    );
}

/// A filled badge with an x cut in the tile colour, bottom-right.
fn badge_x(pixmap: &mut Pixmap, s: f32, badge: Rgb, cut: Rgb) {
    let (cx, cy, r) = (0.74 * s, 0.74 * s, 0.24 * s);
    // A ring in the tile colour separates the badge from the W.
    fill(pixmap, PathBuilder::from_circle(cx, cy, r + 0.05 * s), cut);
    fill(pixmap, PathBuilder::from_circle(cx, cy, r), badge);
    let d = r * 0.45;
    stroke_lines(
        pixmap,
        &[
            (cx - d, cy - d),
            (cx + d, cy + d),
            (f32::NAN, f32::NAN),
            (cx + d, cy - d),
            (cx - d, cy + d),
        ],
        cut,
        0.07 * s,
    );
}

/// Premultiplied RGBA to straight ARGB32, network byte order.
fn to_argb(pixmap: &Pixmap) -> Vec<u8> {
    pixmap
        .pixels()
        .iter()
        .flat_map(|p| {
            let c = p.demultiply();
            [c.alpha(), c.red(), c.green(), c.blue()]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::{THEMES, contrast, palette};

    const STATES: [IconState; 4] = [
        IconState::Wayland,
        IconState::WaylandXwayland,
        IconState::X11,
        IconState::Unknown,
    ];

    // TLT-SRS-077: every registered theme renders all four states at every size.
    #[test]
    fn every_theme_renders_every_state() {
        for (slug, p) in THEMES {
            for state in STATES {
                for style in [IconStyle::Color, IconStyle::Symbolic, IconStyle::Mono] {
                    for size in SIZES {
                        let image = render(state, style, p, size).unwrap();
                        assert_eq!(image.argb.len(), (size * size * 4) as usize, "{slug}");
                        assert!(
                            image.argb.chunks(4).any(|px| px[0] > 0),
                            "{slug} {state:?} empty"
                        );
                    }
                }
            }
        }
    }

    // TLT-SRS-078: every glyph colour reaches 3:1 against its tile.
    #[test]
    fn glyphs_reach_non_text_contrast_on_every_theme() {
        for (slug, p) in THEMES {
            for (role, colour) in [
                ("accent", p.accent),
                ("structure", p.structure),
                ("warning", p.warning),
                ("foreground", p.foreground),
            ] {
                let ratio = contrast(colour, p.background);
                assert!(ratio >= 3.0, "{slug} {role}: {ratio:.2}:1");
            }
        }
    }

    // TLT-SRS-061: the four glyph shapes differ even without colour.
    #[test]
    fn shapes_differ_in_mono() {
        let p = palette("steelbore").unwrap();
        let alpha = |state| -> Vec<u8> {
            render(state, IconStyle::Symbolic, p, 24)
                .unwrap()
                .argb
                .chunks(4)
                .map(|px| px[0])
                .collect()
        };
        let shapes: Vec<Vec<u8>> = STATES.iter().map(|s| alpha(*s)).collect();
        for i in 0..shapes.len() {
            for j in i + 1..shapes.len() {
                assert_ne!(shapes[i], shapes[j], "{:?} vs {:?}", STATES[i], STATES[j]);
            }
        }
    }

    #[test]
    fn colour_icon_uses_the_tile_and_the_role_colour() {
        let p = palette("steelbore").unwrap();
        let image = render(IconState::Wayland, IconStyle::Color, p, 48).unwrap();
        let px = |x: usize, y: usize| {
            let i = (y * 48 + x) * 4;
            (
                image.argb[i],
                Rgb::new(image.argb[i + 1], image.argb[i + 2], image.argb[i + 3]),
            )
        };
        assert_eq!(px(24, 2), (255, p.background), "tile edge");
        assert!(
            image
                .argb
                .chunks(4)
                .any(|c| Rgb::new(c[1], c[2], c[3]) == p.accent && c[0] == 255)
        );
        assert_eq!(render(IconState::Wayland, IconStyle::Color, p, 0), None);
    }
}
