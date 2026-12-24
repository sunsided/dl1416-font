//! Command-line tool for the DL1416 font and lookalike.
//!
//! Subcommands:
//!
//! - `font --out <dir> [--clean] [--classic]` writes the TTF, WOFF, WOFF2, and
//!   OTF files.
//! - `render <text> --out <file.svg> [--clean] [--classic] [--columns N]`
//!   writes a glowing SVG lookalike.
//! - `web --out <file.json> [--clean]` writes the segment and ROM data the web
//!   app loads.
//!
//! `--clean` draws real brackets for `(` and `)` instead of the DL1416 `<`/`>`
//! quirk. `--classic` limits the font to the native `0x20`..=`0x5F` set.

mod svg;
mod webdata;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dl1416_core::font::Font;
use dl1416_core::rom::RomOptions;

/// Parses the command line and runs the chosen subcommand.
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            eprintln!();
            eprintln!("{USAGE}");

            ExitCode::FAILURE
        }
    }
}

/// Usage text shown on error.
const USAGE: &str = "\
usage:
  dl1416 font   --out <dir>       [--clean] [--classic]
  dl1416 render <text> --out <f>  [--clean] [--classic] [--columns N]
  dl1416 web    --out <file.json> [--clean]";

/// Dispatches to a subcommand based on the first argument.
fn run(args: &[String]) -> Result<(), String> {
    let (command, rest) = args.split_first().ok_or("missing subcommand")?;

    match command.as_str() {
        "font" => run_font(rest),
        "render" => run_render(rest),
        "web" => run_web(rest),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");

            Ok(())
        }
        other => Err(format!("unknown subcommand {other:?}")),
    }
}

/// Runs the `font` subcommand: writes every font format into a directory.
fn run_font(args: &[String]) -> Result<(), String> {
    let parsed = Args::parse(args)?;
    let opts = parsed.rom_options();
    let extended = !parsed.classic;
    let out = parsed.out.ok_or("font needs --out <dir>")?;
    let font = Font::build(opts, extended, "DL1416");

    std::fs::create_dir_all(&out).map_err(|e| format!("cannot create {}: {e}", out.display()))?;
    write_file(&out.join("DL1416.ttf"), &font.ttf_bytes())?;
    write_file(&out.join("DL1416.woff"), &font.woff_bytes())?;
    write_file(&out.join("DL1416.woff2"), &font.woff2_bytes())?;
    write_file(&out.join("DL1416.otf"), &font.otf_bytes())?;

    println!(
        "wrote TTF, WOFF, WOFF2, OTF ({} glyphs) to {}",
        font.glyph_count(),
        out.display()
    );

    Ok(())
}

/// Runs the `render` subcommand: writes a glowing SVG of the text.
fn run_render(args: &[String]) -> Result<(), String> {
    let parsed = Args::parse(args)?;
    let opts = parsed.rom_options();
    let columns = parsed.columns;
    let out = parsed.out.ok_or("render needs --out <file.svg>")?;
    let text = parsed.text.ok_or("render needs text to display")?;
    let svg = svg::render(&text, opts, columns);

    write_file(&out, svg.as_bytes())?;
    println!("wrote SVG for {text:?} to {}", out.display());

    Ok(())
}

/// Runs the `web` subcommand: writes the segment and ROM JSON.
fn run_web(args: &[String]) -> Result<(), String> {
    let parsed = Args::parse(args)?;
    let opts = parsed.rom_options();
    let out = parsed.out.ok_or("web needs --out <file.js|.json>")?;
    let json = webdata::build(opts);

    // A `.js` file assigns a global, so the web app loads it with a `<script>`
    // tag and runs from `file://` with no server and no `fetch`.
    let body = if out.extension().is_some_and(|e| e == "js") {
        format!("window.DL1416_DATA = {json};\n")
    } else {
        json
    };

    write_file(&out, body.as_bytes())?;
    println!("wrote web data to {}", out.display());

    Ok(())
}

/// Writes bytes to a file, mapping any I/O error to a message.
fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    std::fs::write(path, bytes).map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Parsed command-line options shared by the subcommands.
struct Args {
    /// The output path (`--out`).
    out: Option<PathBuf>,
    /// The positional text to render (`render` only).
    text: Option<String>,
    /// Number of digits per row (`--columns`).
    columns: Option<usize>,
    /// Whether to draw clean brackets instead of the paren quirk (`--clean`).
    clean: bool,
    /// Whether to limit the font to the native set (`--classic`).
    classic: bool,
}

impl Args {
    /// Parses flags and at most one positional argument.
    fn parse(args: &[String]) -> Result<Self, String> {
        let mut parsed = Args {
            out: None,
            text: None,
            columns: None,
            clean: false,
            classic: false,
        };

        let mut iter = args.iter();
        while let Some(arg) = iter.next() {
            match split_flag(arg) {
                ("--out", value) => {
                    parsed.out = Some(PathBuf::from(take(value, &mut iter, "--out")?));
                }
                ("--columns", value) => {
                    let text = take(value, &mut iter, "--columns")?;
                    let n = text
                        .parse()
                        .map_err(|_| format!("--columns wants a number, got {text:?}"))?;
                    parsed.columns = Some(n);
                }
                ("--clean", _) => parsed.clean = true,
                ("--classic", _) => parsed.classic = true,
                (other, _) if other.starts_with('-') => {
                    return Err(format!("unknown flag {other:?}"))
                }
                _ => {
                    if parsed.text.replace(arg.clone()).is_some() {
                        return Err("more than one text argument".to_string());
                    }
                }
            }
        }

        Ok(parsed)
    }

    /// The ROM options implied by the flags.
    fn rom_options(&self) -> RomOptions {
        RomOptions {
            paren_quirks: !self.clean,
        }
    }
}

/// Splits `--flag=value` into its parts; a plain flag yields an empty value.
fn split_flag(arg: &str) -> (&str, Option<&str>) {
    match arg.split_once('=') {
        Some((flag, value)) => (flag, Some(value)),
        None => (arg, None),
    }
}

/// Returns an inline `=value`, or the next argument, for a flag that needs one.
fn take<'a>(
    inline: Option<&'a str>,
    iter: &mut std::slice::Iter<'a, String>,
    flag: &str,
) -> Result<String, String> {
    if let Some(value) = inline {
        return Ok(value.to_string());
    }

    iter.next()
        .cloned()
        .ok_or_else(|| format!("{flag} needs a value"))
}
