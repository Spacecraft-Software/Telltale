// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Standard §11.6 two-stage theme resolution (TLT-SRS-076).

use crate::palette::{DEFAULT_THEME, MONO_THEME, counterpart, is_registered, polarity};

/// Suffix of the accessible-mode sibling of a palette (§11.1.1).
const HIGH_CONTRAST: &str = "-high-contrast";

/// The values each resolution source supplied. `None` means the source said
/// nothing. Gathering them (reading files, the environment, the portal) is
/// the caller's job.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sources {
    /// Stage 1, source 1: `--theme`.
    pub flag: Option<String>,
    /// Stage 1, source 1: `[theme] name` in the configuration file.
    pub config: Option<String>,
    /// Stage 1, source 2: `SPACECRAFT_THEME`.
    pub env: Option<String>,
    /// Stage 1, source 3: the declaration file's `active` key.
    pub declaration: Option<String>,
    /// Stage 1, source 4: the platform prefers a light canvas (GUI only).
    pub prefers_light: Option<bool>,
    /// Stage 2, source 2: `NO_COLOR` is set.
    pub no_color: bool,
    /// Stage 2, source 3: §18.1 accessible mode is on.
    pub accessible: bool,
    /// Stage 2, source 4: the platform asks for high contrast.
    pub platform_high_contrast: bool,
}

/// The outcome of resolution.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolved {
    /// The theme to render: a registered slug.
    pub theme: String,
    /// The stage-1 base palette.
    pub base: String,
    /// The source that chose the base palette.
    pub base_source: &'static str,
    /// The source that chose the variant (`base` when none applied).
    pub variant_source: &'static str,
}

impl Resolved {
    /// Returns `true` when the mono theme was chosen.
    #[must_use]
    pub fn is_mono(&self) -> bool {
        self.theme == MONO_THEME
    }
}

/// What a stage-1 slug means.
enum Candidate {
    /// A base palette.
    Base(String),
    /// A pinned `-high-contrast` sibling of a base palette.
    HighContrast(String),
    /// The pinned mono theme; the base still comes from a lower source.
    Mono,
}

/// Interprets a slug; `None` when it is not registered (it is then skipped,
/// never fatal).
fn candidate(slug: &str) -> Option<Candidate> {
    let slug = slug.trim();
    if slug == MONO_THEME {
        return Some(Candidate::Mono);
    }
    if !is_registered(slug) {
        return None;
    }
    Some(match slug.strip_suffix(HIGH_CONTRAST) {
        Some(base) => Candidate::HighContrast(base.to_owned()),
        None => Candidate::Base(slug.to_owned()),
    })
}

/// Resolves the theme from `sources`.
#[must_use]
pub fn resolve(sources: &Sources) -> Resolved {
    let stage1 = [
        (sources.flag.as_deref(), "--theme"),
        (sources.config.as_deref(), "config"),
        (sources.env.as_deref(), "SPACECRAFT_THEME"),
        (sources.declaration.as_deref(), "declaration file"),
    ];

    let mut pinned: Option<(String, &'static str)> = None;
    let mut base: Option<(String, &'static str)> = None;
    for (value, source) in stage1 {
        let Some(found) = value.and_then(candidate) else {
            continue;
        };
        match found {
            Candidate::Base(slug) => {
                base = Some((slug, source));
                break;
            }
            Candidate::HighContrast(slug) => {
                pinned.get_or_insert((format!("{slug}{HIGH_CONTRAST}"), source));
                base = Some((slug, source));
                break;
            }
            Candidate::Mono => {
                pinned.get_or_insert((MONO_THEME.to_owned(), source));
            }
        }
    }

    let (base, base_source) = base.unwrap_or_else(|| match sources.prefers_light {
        Some(true) if polarity(DEFAULT_THEME) == Some("dark") => (
            counterpart(DEFAULT_THEME)
                .unwrap_or(DEFAULT_THEME)
                .to_owned(),
            "platform color scheme",
        ),
        Some(_) => (DEFAULT_THEME.to_owned(), "platform color scheme"),
        None => (DEFAULT_THEME.to_owned(), "default"),
    });

    let high_contrast = format!("{base}{HIGH_CONTRAST}");
    let (theme, variant_source) = if let Some((slug, source)) = pinned {
        (slug, source)
    } else if sources.no_color {
        (MONO_THEME.to_owned(), "NO_COLOR")
    } else if sources.accessible && is_registered(&high_contrast) {
        (high_contrast, "accessible mode")
    } else if sources.platform_high_contrast && is_registered(&high_contrast) {
        (high_contrast, "platform high contrast")
    } else {
        (base.clone(), "base")
    };

    Resolved {
        theme,
        base,
        base_source,
        variant_source,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[expect(
        clippy::unnecessary_wraps,
        reason = "builds the Option fields of Sources"
    )]
    fn some(s: &str) -> Option<String> {
        Some(s.to_owned())
    }

    #[test]
    fn default_when_silent() {
        let r = resolve(&Sources::default());
        assert_eq!(
            (r.theme.as_str(), r.base_source, r.variant_source),
            ("steelbore", "default", "base")
        );
    }

    #[test]
    fn stage_one_precedence() {
        let s = Sources {
            flag: some("tokyonight"),
            config: some("steelbore-blue"),
            env: some("steelbore-magnetar"),
            declaration: some("steelbore-biolume"),
            ..Sources::default()
        };
        assert_eq!(resolve(&s).theme, "tokyonight");
        let s = Sources { flag: None, ..s };
        assert_eq!(resolve(&s).base_source, "config");
        let s = Sources { config: None, ..s };
        assert_eq!(resolve(&s).theme, "steelbore-magnetar");
        let s = Sources { env: None, ..s };
        assert_eq!(resolve(&s).base_source, "declaration file");
    }

    #[test]
    fn unusable_slug_falls_through() {
        let s = Sources {
            flag: some("no-such-theme"),
            env: some("steelbore-classic"), // registered palette, but not in the §11.6.1 set
            declaration: some("steelbore-green"),
            ..Sources::default()
        };
        let r = resolve(&s);
        assert_eq!(
            (r.theme.as_str(), r.base_source),
            ("steelbore-green", "declaration file")
        );
    }

    #[test]
    fn light_preference_picks_the_counterpart() {
        let s = Sources {
            prefers_light: Some(true),
            ..Sources::default()
        };
        assert_eq!(resolve(&s).theme, "steelbore-navywhite");
        let s = Sources {
            prefers_light: Some(false),
            ..Sources::default()
        };
        assert_eq!(resolve(&s).theme, "steelbore");
    }

    #[test]
    fn stage_two_overlays_never_change_the_palette() {
        let base = Sources {
            env: some("steelbore-blue"),
            ..Sources::default()
        };
        let accessible = Sources {
            accessible: true,
            ..base.clone()
        };
        assert_eq!(resolve(&accessible).theme, "steelbore-blue-high-contrast");
        let platform = Sources {
            platform_high_contrast: true,
            ..base.clone()
        };
        assert_eq!(resolve(&platform).variant_source, "platform high contrast");
        let no_color = Sources {
            no_color: true,
            accessible: true,
            ..base
        };
        assert_eq!(resolve(&no_color).theme, "steelbore-mono");
    }

    #[test]
    fn pinned_variants_win_stage_two() {
        let s = Sources {
            flag: some("steelbore-high-contrast"),
            no_color: true,
            ..Sources::default()
        };
        let r = resolve(&s);
        assert_eq!(
            (r.theme.as_str(), r.base.as_str()),
            ("steelbore-high-contrast", "steelbore")
        );
        let s = Sources {
            flag: some("steelbore-mono"),
            env: some("tokyonight"),
            ..Sources::default()
        };
        let r = resolve(&s);
        assert_eq!(
            (r.theme.as_str(), r.base.as_str()),
            ("steelbore-mono", "tokyonight")
        );
    }
}
