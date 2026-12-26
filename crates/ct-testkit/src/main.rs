//! `ct-testkit` CLI: canonical dump, semantic compare and oracle fixtures.
#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use std::process;

use ct_testkit::compare::{compare_all, compare_fixture};

#[derive(Parser, Debug)]
#[command(
    name = "ct-testkit",
    about = "Canonical dump, compare and oracle fixtures"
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
}

fn main() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Command::Compare {
            fixture,
            with_timestamps,
        } => match fixture {
            Some(name) => {
                let report = compare_fixture(&name, with_timestamps)?;
                let text = serde_json::to_string_pretty(&report).map_err(|err| err.to_string())?;
                println!("{text}");
                if !report.exact {
                    process::exit(1);
                }
            }
            // 阶段一暂不纳入 multifile；T1.6 合并后在 compare_all 接入。
            None => {
                let summary = compare_all(with_timestamps, false)?;
                let text = serde_json::to_string_pretty(&summary).map_err(|err| err.to_string())?;
                println!("{text}");
                if !(summary.exact && summary.difference_count == 0) {
                    process::exit(1);
                }
            }
        },
    }
    Ok(())
}
