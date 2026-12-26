#![forbid(unsafe_code)]

//! Command line entry for ct-testkit.

use std::path::Path;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use ct_testkit::compare::compare_fixture;
use ct_testkit::{list_fixtures, resolve_fixture, sha256_file};

#[derive(Debug, Parser)]
#[command(
    name = "ct-testkit",
    version,
    about = "Fixtures and comparison toolkit"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// List fixture files relative to the fixtures directory.
    List {
        /// Emit a JSON array instead of one path per line.
        #[arg(long)]
        json: bool,
    },
    /// Print the SHA-256 of a fixture (name relative to fixtures dir or any path).
    Hash {
        /// Fixture name or file path.
        fixture: String,
    },
    /// Compare a .ctb/.ctd fixture against independent storage truth (T1.2/T1.3 minimal harness).
    Compare {
        /// Fixture name or file path (relative names resolve under fixtures/).
        #[arg(long)]
        fixture: String,
        /// Keep raw timestamp values instead of normalizing them to "<TS>".
        #[arg(long)]
        with_timestamps: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("ct-testkit: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<(), String> {
    match cli.command {
        Commands::List { json } => {
            let files = list_fixtures().map_err(|e| format!("cannot list fixtures: {e}"))?;
            if json {
                let text = serde_json::to_string_pretty(&files)
                    .map_err(|e| format!("cannot encode list: {e}"))?;
                println!("{text}");
            } else {
                for f in files {
                    println!("{f}");
                }
            }
            Ok(())
        }
        Commands::Hash { fixture } => {
            let path = resolve_fixture(&fixture);
            if !Path::new(&path).is_file() {
                return Err(format!("fixture not found: {fixture}"));
            }
            let digest = sha256_file(&path).map_err(|e| format!("cannot hash {fixture}: {e}"))?;
            println!("{digest}  {fixture}");
            Ok(())
        }
        Commands::Compare {
            fixture,
            with_timestamps,
        } => {
            let report = compare_fixture(&fixture, with_timestamps)?;
            let text = serde_json::to_string_pretty(&report)
                .map_err(|e| format!("cannot encode compare report: {e}"))?;
            println!("{text}");
            if report.exact {
                Ok(())
            } else {
                Err(format!(
                    "comparison failed: {} difference(s)",
                    report.difference_count
                ))
            }
        }
    }
}
