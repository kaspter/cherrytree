//! `ct-testkit` CLI: canonical dump, semantic compare, oracle fixtures and the
//! T2.4 roundtrip harness.
#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use std::process;

use ct_testkit::compare::compare_fixture_report;
use ct_testkit::roundtrip::{run_all, run_fixture, validate_cases};

#[derive(Parser, Debug)]
#[command(
    name = "ct-testkit",
    about = "Canonical dump, compare, roundtrip and oracle fixtures"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// Compare a fixture against its independent truth source.
    Compare {
        /// Fixture name (fixtures directory) or explicit path.
        #[arg(short, long)]
        fixture: Option<String>,
        /// Keep original timestamps instead of masking them as `<TS>`.
        #[arg(short, long)]
        with_timestamps: bool,
    },
    /// Roundtrip property harness over generated documents and fixtures.
    Roundtrip {
        /// Run the full property loop plus every included fixture.
        #[arg(long)]
        all: bool,
        /// Single fixture name or explicit path (mutually exclusive with `--all`).
        #[arg(long)]
        fixture: Option<String>,
        /// Restrict the fixture loop to one target format token.
        #[arg(long)]
        format: Option<String>,
        /// Property loop root seed (default `20261227`).
        #[arg(long, default_value_t = 20261227)]
        seed: u64,
        /// Property loop case count (minimum 100).
        #[arg(long, default_value_t = 100)]
        cases: usize,
        /// Keep original timestamps instead of masking them as `<TS>`.
        #[arg(long)]
        with_timestamps: bool,
    },
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|err| err.to_string())?;
    println!("{text}");
    Ok(())
}

fn main() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Command::Compare {
            fixture,
            with_timestamps,
        } => match fixture {
            Some(name) => {
                let report = compare_fixture_report(&name, with_timestamps);
                print_json(&report)?;
                if !report.exact {
                    process::exit(1);
                }
            }
            None => {
                let summary = ct_testkit::compare::compare_all(with_timestamps)?;
                print_json(&summary)?;
                if !(summary.exact && summary.difference_count == 0) {
                    process::exit(1);
                }
            }
        },
        Command::Roundtrip {
            all,
            fixture,
            format,
            seed,
            cases,
            with_timestamps,
        } => {
            if let Err(err) = validate_cases(cases) {
                let envelope = serde_json::json!({
                    "schema_version": 1,
                    "mode": "roundtrip",
                    "errors": [err],
                });
                println!("{envelope}");
                process::exit(1);
            }
            match fixture {
                Some(name) => {
                    let report = run_fixture(&name, format.as_deref(), with_timestamps);
                    print_json(&report)?;
                    if report.status != "passed" {
                        process::exit(1);
                    }
                }
                None if all => {
                    let summary = run_all(seed, cases, with_timestamps);
                    print_json(&summary)?;
                    if !summary.exact {
                        process::exit(1);
                    }
                }
                None => {
                    let envelope = serde_json::json!({
                        "schema_version": 1,
                        "mode": "roundtrip",
                        "errors": ["either --all or --fixture <name> must be supplied"],
                    });
                    println!("{envelope}");
                    process::exit(1);
                }
            }
        }
    }
    Ok(())
}
