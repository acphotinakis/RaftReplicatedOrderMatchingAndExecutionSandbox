mod cli;

use clap::Parser;
use rromes::args::CliArgs;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

struct TeeWriter {
    file: Option<File>,
    stdout: bool,
}

impl Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Some(file) = &mut self.file {
            file.write_all(buf)?;
        }
        if self.stdout {
            std::io::stdout().write_all(buf)?;
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if let Some(file) = &mut self.file {
            file.flush()?;
        }
        if self.stdout {
            std::io::stdout().flush()?;
        }
        Ok(())
    }
}

fn build_log_target() -> Result<env_logger::Target, Box<dyn std::error::Error>> {
    let stdout_enabled = std::env::var("RROMES_LOG_STDOUT")
        .map(|v| !matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "false" | "no"))
        .unwrap_or(true);

    match std::env::var("RROMES_LOG_FILE") {
        Ok(path) if !path.trim().is_empty() => {
            if let Some(parent) = Path::new(&path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)?;
            }
            let file = OpenOptions::new().create(true).append(true).open(&path)?;
            Ok(env_logger::Target::Pipe(Box::new(TeeWriter {
                file: Some(file),
                stdout: stdout_enabled,
            })))
        }
        _ if !stdout_enabled => Ok(env_logger::Target::Pipe(Box::new(TeeWriter {
            file: None,
            stdout: false,
        }))),
        _ => Ok(env_logger::Target::Stdout),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let target = build_log_target()?;
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .target(target)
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
