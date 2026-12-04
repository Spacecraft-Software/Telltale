// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The registered palettes, compiled from `assets/steelbore.toml`.

/// An sRGB colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Rgb {
    /// Red channel.
    pub r: u8,
    /// Green channel.
    pub g: u8,
    /// Blue channel.
    pub b: u8,
}

impl Rgb {
    /// Creates a colour from its channels.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// WCAG 2.2 relative luminance.
    #[must_use]
    pub fn luminance(self) -> f64 {
        let channel = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.039_28 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(self.r) + 0.7152 * channel(self.g) + 0.0722 * channel(self.b)
    }
}

/// The eleven §11.1 role tokens of one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Palette {
    /// Canvas.
    pub background: Rgb,
    /// Elevated panels.
    pub surface: Rgb,
    /// Wells.
    pub surface_alt: Rgb,
    /// Body text.
    pub foreground: Rgb,
    /// Primary accent.
    pub accent: Rgb,
    /// Structure, links, borders.
    pub structure: Rgb,
    /// Success.
    pub success: Rgb,
    /// Error.
    pub error: Rgb,
    /// Warning.
    pub warning: Rgb,
    /// Focus indicator.
    pub focus: Rgb,
    /// Borders.
    pub border: Rgb,
}

include!(concat!(env!("OUT_DIR"), "/themes.rs"));

/// Canvas polarity (`dark` or `light`) of a base palette (§11.6.2).
#[must_use]
pub fn polarity(slug: &str) -> Option<&'static str> {
    POLARITY.iter().find(|(k, _)| *k == slug).map(|(_, v)| *v)
}

/// The counterpart palette in the other polarity (§11.6.2).
#[must_use]
pub fn counterpart(slug: &str) -> Option<&'static str> {
    PAIR.iter().find(|(k, _)| *k == slug).map(|(_, v)| *v)
}

/// WCAG 2.2 contrast ratio between two colours (always ≥ 1).
#[must_use]
pub fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (la, lb) = (a.luminance(), b.luminance());
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// The palette of a registered colour theme, or `None` for an unknown slug
/// or the mono theme (which has no colours).
#[must_use]
pub fn palette(slug: &str) -> Option<&'static Palette> {
    THEMES.iter().find(|(s, _)| *s == slug).map(|(_, p)| p)
}

/// Every registered theme slug, mono theme last (§11.6.1).
pub fn registered_slugs() -> impl Iterator<Item = &'static str> {
    THEMES
        .iter()
        .map(|(s, _)| *s)
        .chain(std::iter::once(MONO_THEME))
}

/// The §11.6.4 declaration files, highest precedence first: the user file
/// (under `xdg_config_home`) over the system file.
#[must_use]
pub fn declaration_files(xdg_config_home: &std::path::Path) -> [std::path::PathBuf; 2] {
    let user_relative = USER_FILE.trim_start_matches("$XDG_CONFIG_HOME/");
    [
        xdg_config_home.join(user_relative),
        std::path::PathBuf::from(SYSTEM_FILE),
    ]
}

/// Returns `true` for a registered slug.
pub(crate) fn is_registered(slug: &str) -> bool {
    slug == MONO_THEME || palette(slug).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twenty_one_registered_themes() {
        assert_eq!(REGISTERED_COUNT, 21);
        assert_eq!(registered_slugs().count(), 21);
        assert!(palette(DEFAULT_THEME).is_some());
        assert!(palette(MONO_THEME).is_none());
        assert!(
            palette("steelbore-classic").is_none(),
            "Classic is not registered"
        );
    }

    #[test]
    fn contrast_matches_the_published_matrix() {
        // Steelbore Modern: Platinum Mist on Void Navy is published as 15.09:1.
        let p = palette("steelbore").unwrap();
        let ratio = contrast(p.foreground, p.background);
        assert!((ratio - 15.09).abs() < 0.01, "{ratio}");
    }

    #[test]
    fn resolution_tables_are_compiled() {
        assert_eq!(polarity("steelbore-navywhite"), Some("light"));
        assert_eq!(counterpart("steelbore"), Some("steelbore-navywhite"));
        assert_eq!(ENV_VAR, "SPACECRAFT_THEME");
        let files = declaration_files(std::path::Path::new("/home/u/.config"));
        assert_eq!(
            files[0],
            std::path::PathBuf::from("/home/u/.config/steelbore/theme.toml")
        );
        assert_eq!(
            files[1],
            std::path::PathBuf::from("/etc/steelbore/theme.toml")
        );
    }
}
