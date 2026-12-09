mod cli;

use std::io::Write;
use clap::Parser;
use rromes::args::CliArgs;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(env_logger::Target::Stdout)
        .format(|buf, record| {
            let thread = std::thread::current();
            // Uses the thread's custom name if set, otherwise falls back to its ThreadId
            let thread_id = thread
                .name()
                .map(|n| n.to_string())
                .unwrap_or_else(|| format!("{:?}", thread.id()));

            writeln!(
                buf,
                "[{} {:<5} {} ({})] {}",
                buf.timestamp(),
                record.level(),
                record.target(),
                thread_id,
                record.args()
            )
        })
        .init();

    dotenvy::dotenv().ok();
    log::info!("Starting rromes v{}", env!("CARGO_PKG_VERSION"));
    cli::run(CliArgs::parse().command)
}