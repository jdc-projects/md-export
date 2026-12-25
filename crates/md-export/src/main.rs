#![warn(dead_code_pub_in_binary)] // a false alarm in libraries, so not set for the workspace

mod config;
mod convert;
mod plugins;
mod trust;

use std::{io::stderr, path::PathBuf, process::ExitCode};

use clap::{ArgAction, Parser, Subcommand, ValueEnum};
use tracing::error;
use tracing_subscriber::{EnvFilter, fmt::format::FmtSpan};

/// Converts Markdown to other formats.
#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,

    /// Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or
    /// `.toml` in the current directory, the user's config directory or the computer's
    #[arg(long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Show how long each stage takes; twice for more detail
    #[arg(short, long, global = true, action = ArgAction::Count)]
    verbose: u8,

    /// How to write warnings, errors and logs
    #[arg(long, global = true, value_enum, default_value = "text")]
    log_format: LogFormat,
}

#[derive(Subcommand)]
enum Command {
    Convert(convert::Args),
    /// Works with the config file
    #[command(subcommand)]
    Config(config::Command),
    /// Shows the plugins, and tries them out
    #[command(subcommand)]
    Plugins(plugins::Command),
    /// Says which projects may bring plugins, which are programs, in their own config
    #[command(subcommand)]
    Trust(trust::Command),
}

#[derive(Clone, Copy, ValueEnum)]
enum LogFormat {
    Text,
    Json,
}

/// The exit codes other than 0, which `clap` also follows for wrong arguments.
enum Failure {
    Document(String),
    Usage(String),
    Plugin(String),
}

impl Failure {
    fn message(&self) -> &str {
        let (Self::Document(message) | Self::Usage(message) | Self::Plugin(message)) = self;
        message
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    start_logs(cli.verbose, cli.log_format);
    let config = cli.config.as_deref();
    let result = match cli.command {
        Command::Convert(args) => convert::run(&args, config),
        Command::Config(config::Command::Check) => config::check(config),
        Command::Plugins(command) => plugins::run(&command, config),
        Command::Trust(command) => trust::run(&command),
    };
    let (message, code) = match result {
        Ok(()) => return ExitCode::SUCCESS,
        Err(Failure::Document(message)) => (message, 1),
        Err(Failure::Usage(message)) => (message, 2),
        Err(Failure::Plugin(message)) => (message, 3),
    };
    error!("{message}");
    ExitCode::from(code)
}

fn start_logs(verbose: u8, format: LogFormat) {
    let level = ["warn", "info", "debug"][usize::from(verbose.min(2))];
    let logs = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(format!(
            "off,md_export={level},md_export_core={level}"
        )))
        .with_span_events(FmtSpan::CLOSE)
        .with_writer(stderr);
    match format {
        LogFormat::Text => logs
            .with_timer(())
            .with_target(false)
            .with_ansi(false)
            .init(),
        LogFormat::Json => logs.json().init(),
    }
}
