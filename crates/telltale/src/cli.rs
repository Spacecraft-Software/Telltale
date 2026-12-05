// SPDX-FileCopyrightText: 2026 Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command-line definition (CLI Standard §3 global flags, noun-verb tree).

use clap::{Args, Parser, Subcommand, ValueEnum};

const TOP_EXAMPLES: &str = "\
Examples:
  telltale session get
  telltale session get --json
  telltale describe --json

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const SESSION_GET_EXAMPLES: &str = "\
Examples:
  telltale session get
  telltale session get --json
  telltale session get --json --fields state,conflict

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const SCHEMA_EXAMPLES: &str = "\
Examples:
  telltale schema
  telltale schema session get
  telltale schema session get --provider openai

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const TRAY_RUN_EXAMPLES: &str = "\
Examples:
  telltale tray run
  telltale tray run --icon-style symbolic
  telltale tray run --host-timeout 30 --json

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const BAR_WATCH_EXAMPLES: &str = "\
Examples:
  telltale bar watch --style waybar
  telltale bar watch --style polybar
  telltale bar watch --style plain --json

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

const DESCRIBE_EXAMPLES: &str = "\
Examples:
  telltale describe
  telltale describe --json
  AI_AGENT=my-agent telltale describe

Project: https://Telltale.SpacecraftSoftware.org/
Maintained by Mohamed Hammad <Mohamed.Hammad@SpacecraftSoftware.org>";

/// Telltale: is this session Wayland, Wayland with XWayland, or X11?
#[derive(Debug, Parser)]
#[command(
    name = "telltale",
    about = "Show whether the current session is Wayland, Wayland with XWayland, or X11",
    disable_version_flag = true,
    after_help = TOP_EXAMPLES
)]
pub struct Cli {
    #[command(flatten)]
    pub global: GlobalArgs,
    #[command(subcommand)]
    pub command: Option<Command>,
}

/// The global flags shared by every Spacecraft Software CLI.
#[derive(Debug, Args)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the CLI Standard fixes these flags as independent booleans"
)]
pub struct GlobalArgs {
    /// Alias for `--format json`
    #[arg(long, global = true)]
    pub json: bool,
    /// Output format
    #[arg(long, global = true, value_enum, value_name = "FMT")]
    pub format: Option<FormatArg>,
    /// Restrict the `data` object to these comma-separated fields
    #[arg(long, global = true, value_name = "F1,F2,...", value_delimiter = ',')]
    pub fields: Option<Vec<String>>,
    /// Show what would be done; Telltale never changes anything, so this has no effect
    #[arg(long, global = true)]
    pub dry_run: bool,
    /// Report everything on stderr, including how mode and theme were resolved
    #[arg(short, long, global = true, conflicts_with = "quiet")]
    pub verbose: bool,
    /// Report errors only on stderr
    #[arg(short, long, global = true)]
    pub quiet: bool,
    /// Disable color (same as `--color never`)
    #[arg(long, global = true)]
    pub no_color: bool,
    /// When to use color
    #[arg(long, global = true, value_enum, value_name = "WHEN")]
    pub color: Option<ColorArg>,
    /// Print version, maintainer and project URL
    #[arg(long, global = true)]
    pub version: bool,
    /// Show absolute UTC times; Telltale never shows relative times
    #[arg(long, global = true)]
    pub absolute_time: bool,
    /// End human-mode lines with NUL instead of newline
    #[arg(short = '0', long, global = true)]
    pub print0: bool,
    /// Skip confirmations; Telltale never asks for any
    #[arg(long, global = true)]
    pub yes: bool,
    /// Skip confirmations; Telltale never asks for any
    #[arg(long, global = true)]
    pub force: bool,
    /// Turn on accessible mode (Standard §18.1)
    #[arg(long, global = true, conflicts_with = "no_accessible")]
    pub accessible: bool,
    /// Turn off accessible mode, overriding the environment
    #[arg(long, global = true)]
    pub no_accessible: bool,
    /// Steelbore theme slug, such as `steelbore` or `tokyonight` (Standard §11.6)
    #[arg(long, global = true, value_name = "SLUG")]
    pub theme: Option<String>,
}

/// `--format` values (CLI Standard §2 rule 1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum FormatArg {
    /// One JSON document with `metadata` and `data`
    Json,
    /// The `data` object as one JSON line
    Jsonl,
    /// The envelope as YAML
    Yaml,
    /// A header row and one row of values
    Csv,
    /// Interactive explorer; Telltale has none and falls back to JSON
    Explore,
}

/// `--color` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ColorArg {
    /// Never color
    Never,
    /// Always color
    Always,
    /// Color when writing to a terminal
    Auto,
}

/// The noun-verb command tree.
#[derive(Debug, Subcommand)]
pub enum Command {
    /// The current graphical session
    Session {
        #[command(subcommand)]
        verb: SessionVerb,
    },
    /// The system-tray indicator
    Tray {
        #[command(subcommand)]
        verb: TrayVerb,
    },
    /// Status-bar output
    Bar {
        #[command(subcommand)]
        verb: BarVerb,
    },
    /// Print the JSON Schema of every command, or of one command
    #[command(after_help = SCHEMA_EXAMPLES)]
    Schema {
        /// Limit to one noun, such as `session`
        noun: Option<String>,
        /// Limit to one verb, such as `get`
        verb: Option<String>,
        /// Wrap the schema for an LLM provider's tool-calling API
        #[arg(long, value_enum)]
        provider: Option<Provider>,
    },
    /// Print the capability manifest and the resolved output profile
    #[command(after_help = DESCRIBE_EXAMPLES)]
    Describe,
}

/// Verbs of the `session` noun.
#[derive(Debug, Subcommand)]
pub enum SessionVerb {
    /// Classify the current session as `wayland`, `wayland_xwayland`, `x11` or `unknown`
    #[command(after_help = SESSION_GET_EXAMPLES)]
    Get,
}

/// Verbs of the `tray` noun.
#[derive(Debug, Subcommand)]
pub enum TrayVerb {
    /// Show the session state as a StatusNotifierItem until quit
    #[command(after_help = TRAY_RUN_EXAMPLES)]
    Run {
        /// How the icon is coloured
        #[arg(long, value_enum, value_name = "STYLE")]
        icon_style: Option<IconStyleArg>,
        /// Exit with code 7 if no tray host appears within this many seconds
        #[arg(long, value_name = "SECONDS", value_parser = clap::value_parser!(u32).range(1..=86_400))]
        host_timeout: Option<u32>,
    },
}

/// Verbs of the `bar` noun.
#[derive(Debug, Subcommand)]
pub enum BarVerb {
    /// Print one line now and one after each re-detection (send SIGHUP)
    #[command(after_help = BAR_WATCH_EXAMPLES)]
    Watch {
        /// Line protocol of the target bar
        #[arg(long, value_enum, value_name = "STYLE")]
        style: BarStyle,
    },
}

/// `bar watch --style` values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum BarStyle {
    /// One JSON object per line for a Waybar custom module (also ironbar)
    Waybar,
    /// Text with Polybar colour tags from the resolved theme
    Polybar,
    /// The state slug alone
    Plain,
}

/// `--icon-style` values (TLT-SRS-080).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum IconStyleArg {
    /// The state's colour on a dark or light tile
    Color,
    /// A single-colour glyph without a tile
    Symbolic,
    /// A single-colour glyph on the tile
    Mono,
}

/// `schema --provider` values (Agentic CLI §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum Provider {
    /// Anthropic `tools[].input_schema`
    Anthropic,
    /// `OpenAI` `tools[].function.parameters`
    Openai,
    /// Gemini `function_declarations[].parameters`
    Gemini,
    /// MCP `tools[].inputSchema`
    Mcp,
}
