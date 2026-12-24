#![warn(dead_code_pub_in_binary)] // a false alarm in libraries, so not set for the workspace

use clap::Parser;

/// Converts Markdown to other formats.
#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
struct Cli {}

fn main() {
    Cli::parse();
}
