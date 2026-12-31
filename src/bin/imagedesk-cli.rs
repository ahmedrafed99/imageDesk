//! Command line: batch conversion and Windows registration.

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Parser, Subcommand};
use imagedesk::export::{ExportOptions, SvgMode};
use imagedesk::formats::Format;
use imagedesk::resize::Resize;
use imagedesk::{batch, export};

#[derive(Parser)]
#[command(version, about = "Convert images from the command line")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Convert one or more images to another format
    Convert(Convert),
    /// List the supported formats
    Formats,
    /// Offer ImageDesk to Windows as an image app
    Register {
        /// The window program to open images with [default: imagedesk.exe next to this one]
        #[arg(long)]
        exe: Option<PathBuf>,
        /// Also open the Windows Settings page to make it the default
        #[arg(long)]
        settings: bool,
    },
    /// Remove the Windows registration
    Unregister,
}

#[derive(clap::Args)]
struct Convert {
    #[arg(required = true)]
    inputs: Vec<PathBuf>,
    /// Target format, e.g. png, jpg, webp, svg, ico
    #[arg(short, long, value_parser = parse_format)]
    to: Format,
    /// Output folder [default: next to each input]
    #[arg(short, long)]
    out: Option<PathBuf>,
    /// Width in pixels; the height follows if not given
    #[arg(long)]
    width: Option<u32>,
    #[arg(long)]
    height: Option<u32>,
    /// JPEG/AVIF quality
    #[arg(short, long, value_parser = clap::value_parser!(u8).range(1..=100))]
    quality: Option<u8>,
    /// Color behind transparent areas when the format has none, e.g. #000000
    #[arg(long, value_parser = parse_color)]
    background: Option<[u8; 3]>,
    /// How pixels become SVG
    #[arg(long, default_value = SvgMode::Auto.id(), value_parser = svg_mode_parser())]
    svg: SvgMode,
    /// Replace existing files
    #[arg(short, long)]
    force: bool,
}

fn svg_mode_parser() -> impl TypedValueParser<Value = SvgMode> {
    PossibleValuesParser::new(SvgMode::ALL.map(SvgMode::id)).map(|id| {
        SvgMode::ALL
            .into_iter()
            .find(|mode| mode.id() == id)
            .expect("clap only passes the listed values")
    })
}

fn parse_format(text: &str) -> Result<Format, String> {
    Format::parse(text)
        .filter(|f| f.can_save())
        .ok_or_else(|| format!("unknown output format '{text}' (see `formats`)"))
}

fn parse_color(text: &str) -> Result<[u8; 3], String> {
    let hex = text.trim_start_matches('#');
    match u32::from_str_radix(hex, 16) {
        Ok(v) if hex.len() == 6 => Ok([(v >> 16) as u8, (v >> 8) as u8, v as u8]),
        _ => Err(format!("'{text}' is not a #rrggbb color")),
    }
}

fn convert(args: Convert) -> Result<bool> {
    let defaults = ExportOptions::default();
    let options = export::ExportOptions {
        resize: Resize {
            width: args.width,
            height: args.height,
        },
        quality: args.quality.unwrap_or(defaults.quality),
        background: args.background.unwrap_or(defaults.background),
        svg_mode: args.svg,
    };
    if let Some(folder) = &args.out {
        std::fs::create_dir_all(folder)
            .with_context(|| format!("cannot create {}", folder.display()))?;
    }
    let mut all_ok = true;
    for input in &args.inputs {
        match batch::convert(input, args.to, args.out.as_deref(), &options, args.force) {
            Ok(output) => println!("{} -> {}", input.display(), output.display()),
            Err(e) => {
                eprintln!("{}: {e:#}", input.display());
                all_ok = false;
            }
        }
    }
    Ok(all_ok)
}

fn list_formats() {
    for format in Format::ALL {
        let mode = match (format.can_open(), format.can_save()) {
            (true, true) => "open + save",
            (true, false) => "open only",
            _ => "save only",
        };
        println!(
            "{:<9} {mode:<12} {}",
            format.name(),
            format.extensions().join(", ")
        );
    }
}

#[cfg(windows)]
fn register(exe: Option<PathBuf>, settings: bool) -> Result<()> {
    use imagedesk::register;

    let exe = match exe {
        Some(exe) => std::path::absolute(exe)?,
        None => std::env::current_exe()?.with_file_name("imagedesk.exe"),
    };
    anyhow::ensure!(exe.is_file(), "{} does not exist", exe.display());
    register::register(&exe)?;
    println!("Registered {}", exe.display());
    if settings {
        register::open_default_apps_settings()?;
    }
    Ok(())
}

fn run() -> Result<bool> {
    match Cli::parse().command {
        Command::Convert(args) => return convert(args),
        Command::Formats => list_formats(),
        #[cfg(windows)]
        Command::Register { exe, settings } => register(exe, settings)?,
        #[cfg(windows)]
        Command::Unregister => {
            imagedesk::register::unregister()?;
            println!("Registration removed");
        }
        #[cfg(not(windows))]
        _ => anyhow::bail!("registration is only available on Windows"),
    }
    Ok(true)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
