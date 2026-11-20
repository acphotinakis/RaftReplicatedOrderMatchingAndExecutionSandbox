mod cli;

use clap::Parser;
use rromes::args::CliArgs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenvy::dotenv().ok();
    cli::run(CliArgs::parse().command)
}
