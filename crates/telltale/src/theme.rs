// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Gathering the theme-resolution sources and the user configuration.
//!
//! Everything here only reads: the configuration file, the §11.6.4
//! declaration files, the environment and the desktop portal. Telltale never
//! creates or changes a file (TLT-SRS-075).

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use telltale_theme::{ENV_VAR, Resolved, Sources, declaration_files, resolve};

use crate::profile::{Env, Profile};

/// Largest configuration or declaration file read. Real files are a few
/// lines; the cap keeps a hostile or mistaken path from being slurped.
const MAX_FILE_BYTES: u64 = 64 * 1024;

/// How long the desktop portal has to answer. It answers in microseconds;
/// a stuck portal must not delay the tray's start-up noticeably.
const PORTAL_TIMEOUT: Duration = Duration::from_millis(500);

/// `$XDG_CONFIG_HOME/telltale/config.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub theme: ThemeSection,
    pub icon_style: Option<String>,
}

/// The `[theme]` table of the configuration file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ThemeSection {
    pub name: Option<String>,
}

/// The §11.6.4 declaration file: only the `active` key is read.
#[derive(Debug, Default, Deserialize)]
struct Declaration {
    active: Option<String>,
}

/// `$XDG_CONFIG_HOME`, falling back to `$HOME/.config`.
pub fn config_home(env: &Env) -> Option<PathBuf> {
    env.get("XDG_CONFIG_HOME")
        .filter(|v| v.starts_with('/'))
        .map(PathBuf::from)
        .or_else(|| {
            env.get("HOME")
                .filter(|v| v.starts_with('/'))
                .map(|h| Path::new(h).join(".config"))
        })
}

/// Reads a small TOML file. Missing, unreadable or malformed files yield
/// `Err` with a reason; the caller decides whether to warn.
fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<Option<T>, String> {
    let metadata = match std::fs::metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    if metadata.len() > MAX_FILE_BYTES {
        return Err(format!(
            "{}: larger than {MAX_FILE_BYTES} bytes",
            path.display()
        ));
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text)
        .map(Some)
        .map_err(|e| format!("{}: {}", path.display(), e.message()))
}

/// Loads the configuration file; problems are returned as warnings.
pub fn load_config(env: &Env) -> (Config, Option<String>) {
    let Some(home) = config_home(env) else {
        return (Config::default(), None);
    };
    match read_toml::<Config>(&home.join("telltale/config.toml")) {
        Ok(config) => (config.unwrap_or_default(), None),
        Err(reason) => (Config::default(), Some(reason)),
    }
}

/// The `active` key from the first declaration file that supplies one.
fn declared_theme(env: &Env) -> Option<String> {
    let home = config_home(env).unwrap_or_default();
    declaration_files(&home).iter().find_map(|path| {
        read_toml::<Declaration>(path)
            .ok()
            .flatten()
            .and_then(|d| d.active)
    })
}

/// The desktop portal's appearance settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Portal {
    /// `color-scheme`: `Some(true)` prefers light, `Some(false)` dark.
    pub prefers_light: Option<bool>,
    /// `contrast` is 1 (high).
    pub high_contrast: bool,
}

/// Reads `org.freedesktop.appearance` from the desktop portal. Any failure
/// (no portal, no session bus) reads as "no preference".
pub fn read_portal() -> Portal {
    let Ok(connection) = zbus::blocking::connection::Builder::session()
        .and_then(|b| b.method_timeout(PORTAL_TIMEOUT).build())
    else {
        return Portal::default();
    };
    let read = |key: &str| -> Option<u32> {
        let proxy = zbus::blocking::Proxy::new(
            &connection,
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            "org.freedesktop.portal.Settings",
        )
        .ok()?;
        let value: zbus::zvariant::OwnedValue = proxy
            .call("ReadOne", &("org.freedesktop.appearance", key))
            .ok()?;
        u32::try_from(value).ok()
    };
    Portal {
        // 0: no preference, 1: dark, 2: light.
        prefers_light: match read("color-scheme") {
            Some(1) => Some(false),
            Some(2) => Some(true),
            _ => None,
        },
        // 0: normal, 1: high.
        high_contrast: read("contrast") == Some(1),
    }
}

/// Resolves the theme for this invocation. `portal` is `None` for commands
/// that do not render graphics (the platform preference is GUI-only).
pub fn resolve_theme(
    profile: &Profile,
    flag: Option<&str>,
    config: &Config,
    env: &Env,
    portal: Option<Portal>,
) -> Resolved {
    let sources = Sources {
        flag: flag.map(str::to_owned),
        config: config.theme.name.clone(),
        env: env.get(ENV_VAR).map(str::to_owned),
        declaration: declared_theme(env),
        prefers_light: portal.and_then(|p| p.prefers_light),
        no_color: env.is_set("NO_COLOR"),
        accessible: profile.accessible,
        platform_high_contrast: portal.is_some_and(|p| p.high_contrast),
    };
    resolve(&sources)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_parses_and_ignores_unknown_keys() {
        let config: Config =
            toml::from_str("icon_style = \"mono\"\nextra = 1\n[theme]\nname = \"tokyonight\"\n")
                .unwrap();
        assert_eq!(config.icon_style.as_deref(), Some("mono"));
        assert_eq!(config.theme.name.as_deref(), Some("tokyonight"));
    }

    #[test]
    fn config_home_requires_absolute_paths() {
        let env = Env::from_pairs(&[("XDG_CONFIG_HOME", "relative"), ("HOME", "/home/u")]);
        assert_eq!(config_home(&env), Some(PathBuf::from("/home/u/.config")));
        assert_eq!(config_home(&Env::default()), None);
    }

    #[test]
    fn missing_files_are_silent_and_bad_files_warn() {
        let dir = std::env::temp_dir().join(format!("telltale-config-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("telltale")).unwrap();
        let env = Env::from_pairs(&[("XDG_CONFIG_HOME", dir.to_str().unwrap())]);
        assert_eq!(load_config(&env), (Config::default(), None));
        std::fs::write(dir.join("telltale/config.toml"), "[theme\n").unwrap();
        let (config, warning) = load_config(&env);
        assert_eq!(config, Config::default());
        assert!(warning.is_some());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
