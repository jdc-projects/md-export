#![warn(dead_code_pub_in_binary)] // a false alarm in libraries, so not set for the workspace

mod config;
mod convert;
mod designs;
mod docs;
mod fonts;
mod install;
mod jobs;
mod outputs;
mod parallel;
mod plugins;
mod progress;
mod report;
mod trust;
mod upgrade;
mod watch;

use std::{
    env,
    io::{IsTerminal, stderr},
    path::PathBuf,
    process::ExitCode,
};

use clap::{ArgAction, CommandFactory, Parser, Subcommand, ValueEnum, error::ErrorKind};
use tracing::error;
use tracing_subscriber::{EnvFilter, fmt::format::FmtSpan};

/// Converts Markdown to other formats.
#[derive(Parser)]
#[command(
    version,
    after_help = "Without a command, runs every job in the config."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Config file; by default the one `MD_EXPORT_CONFIG` names, or else the first `md-export.yaml`, `.yml` or
    /// `.toml` in the current directory, the user's config directory or the computer's
    #[arg(long, global = true, value_name = "FILE")]
    config: Option<PathBuf>,

    /// Show how long each stage takes; twice for more detail
    #[arg(short, long, global = true, action = ArgAction::Count)]
    verbose: u8,

    /// Show only warnings and errors: neither progress nor what was converted
    #[arg(short, long, global = true)]
    quiet: bool,

    #[command(flatten)]
    variables: config::Variables,

    /// How to write warnings, errors and logs
    #[arg(long, global = true, value_enum, default_value = "text")]
    log_format: LogFormat,
}

#[derive(Subcommand)]
enum Command {
    Convert(convert::Args),
    /// Runs one of the config's jobs, each of which converts several documents
    Run {
        /// Its name in the config
        job: String,
        /// How it looks: the name of a design, or the directory of one. Replaces those in the config
        #[arg(long, value_name = "NAME")]
        design: Option<String>,
        /// Run again whenever its documents, or anything that they use, change, until Ctrl-C
        #[arg(long)]
        watch: bool,
        #[command(flatten)]
        variables: config::Variables,
    },
    /// Works with the config file
    #[command(subcommand)]
    Config(config::Command),
    /// Shows, tries out and installs plugins
    #[command(subcommand)]
    Plugins(plugins::Command),
    /// Shows, makes and tries out designs, which say how documents look
    #[command(subcommand)]
    Designs(designs::Command),
    /// Installs the fonts that the config names from Google Fonts
    #[command(subcommand)]
    Fonts(fonts::Command),
    /// Says which projects and owners of Git repositories may bring plugins, which are programs
    #[command(subcommand)]
    Trust(trust::Command),
    /// Installs what the config uses, as the lock file beside it says: plugins and designs from Git repositories, and
    /// fonts from Google Fonts
    Install {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
    /// Updates what the config uses, and the lock file beside it. For md-export itself, use `upgrade`
    Update {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
        /// Until 2.0, for md-export itself
        #[arg(long, hide = true, conflicts_with = "yes")]
        check: bool,
        /// For an older copy that has just put this one in place. Every version must keep it
        #[arg(long, hide = true, conflicts_with_all = ["yes", "check"])]
        finish: bool,
    },
    /// Upgrades md-export itself, over the network, if the install script installed it
    Upgrade {
        /// Only say whether there is a newer version, whatever installed this one
        #[arg(long)]
        check: bool,
    },
    /// Opens the documentation of this version in the browser, without a network
    Docs {
        /// Only print where the page is
        #[arg(long)]
        path: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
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
    /// The same kind of failure, said in another way.
    fn with(&self, message: String) -> Self {
        match self {
            Self::Document(_) => Self::Document(message),
            Self::Usage(_) => Self::Usage(message),
            Self::Plugin(_) => Self::Plugin(message),
        }
    }

    fn message(&self) -> &str {
        let (Self::Document(message) | Self::Usage(message) | Self::Plugin(message)) = self;
        message
    }
}

fn main() -> ExitCode {
    md_export_core::lead_if_asked();
    #[cfg(feature = "profile")]
    let _heap = md_export_heap::record("md-export").expect("this build can record");
    let code = run();
    if code == ExitCode::SUCCESS {
        upgrade::newer::say();
    }
    code
}

fn run() -> ExitCode {
    let cli = Cli::parse();
    // Not `conflicts_with`, which misses one before the command and one after it.
    if cli.quiet && cli.verbose > 0 {
        let message = "--quiet cannot be used with --verbose";
        Cli::command()
            .error(ErrorKind::ArgumentConflict, message)
            .exit();
    }
    start_logs(cli.verbose, cli.log_format);
    allow_messages(&cli);
    let config = cli.config.as_deref();
    let mut set = cli.variables.set;
    let result = match cli.command {
        Some(Command::Convert(mut args)) => {
            args.variables.set.splice(0..0, set);
            convert::run(&args, config)
        }
        Some(Command::Run {
            job,
            design,
            watch,
            variables,
        }) => {
            set.extend(variables.set);
            jobs::run(&job, design.as_deref(), &set, config, watch)
        }
        Some(_) if !set.is_empty() => Err(Failure::Usage(
            "--set is only for converting documents".into(),
        )),
        Some(Command::Config(config::Command::Check)) => config::check(config),
        Some(Command::Plugins(command)) => plugins::run(&command, config),
        Some(Command::Designs(command)) => designs::run(&command, config),
        Some(Command::Fonts(command)) => fonts::run(&command, config),
        Some(Command::Trust(command)) => trust::run(&command),
        Some(Command::Install { yes }) => install::install_all(config, yes),
        Some(Command::Update { finish: true, .. }) => upgrade::finish(),
        Some(Command::Update { check: true, .. }) => Err(Failure::Usage(
            "`update` is for what the config uses since 2.0; for md-export itself, run `md-export upgrade --check`"
                .into(),
        )),
        Some(Command::Update { yes, .. }) => install::update_all(config, yes),
        Some(Command::Upgrade { check }) => upgrade::run(check),
        Some(Command::Docs { path }) => docs::run(path),
        None => match jobs::run_all(&set, config) {
            Ok(false) => {
                let _ = Cli::command().write_help(&mut stderr());
                return ExitCode::from(2);
            }
            result => result.map(|_| ()),
        },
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

/// Scripts expect to hear only of what is wrong, unless they ask for JSON, which they can tell apart.
fn allow_messages(cli: &Cli) {
    if cli.quiet {
        return;
    }
    if cli.log_format == LogFormat::Json {
        report::allow(report::Style::Json);
    } else if stderr().is_terminal() {
        report::allow(report::Style::Text);
        let is_dumb = env::var_os("TERM").is_some_and(|name| name == "dumb");
        if cli.verbose == 0 && !is_dumb {
            progress::allow();
        }
    }
}

fn start_logs(verbose: u8, format: LogFormat) {
    let level = ["warn", "info", "debug"][usize::from(verbose.min(2))];
    let logs = tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::new(format!(
            "off,md_export={level},md_export_core={level},md_export_install={level},{}=info",
            report::TARGET
        )))
        .with_span_events(FmtSpan::CLOSE)
        .with_writer(|| progress::Above);
    match format {
        LogFormat::Text => logs
            .with_timer(())
            .with_target(false)
            .with_ansi(false)
            .init(),
        LogFormat::Json => logs.json().init(),
    }
}
