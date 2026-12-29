use std::path::Path;

use crate::{
    Failure,
    config::Source,
    install::{How, What, run as install},
};

#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Downloads the fonts that the config and its designs name from Google Fonts, as they are in the lock file beside it
    Install {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
    /// Downloads the newest version of each font that the config and its designs name, and changes the lock file
    Update {
        /// Do not ask first
        #[arg(long)]
        yes: bool,
    },
}

pub(crate) fn run(command: &Command, config: Option<&Path>) -> Result<(), Failure> {
    let (Command::Install { yes } | Command::Update { yes }) = command;
    let how = How {
        is_agreed: *yes,
        is_update: matches!(command, Command::Update { .. }),
    };
    install(&Source::find(config)?, What::Fonts, how)
}
