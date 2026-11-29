//! The binary: parse, run one verb, print what it said, and on the standard
//! error what its reading left out.
//!
//! Five exit statuses and no sixth ([`prodrome_cli::exit::Exit`]): 0 for an
//! answer, 1 for a verdict that failed (`verify` with findings), 2 for a
//! refusal, 3 for a todo that the store does not hold, and 4 for a store that
//! does not verify, where `--json` prints nothing.

#![forbid(unsafe_code)]

use clap::Parser;

use prodrome_cli::command::Cli;
use prodrome_cli::exit::Exit;
use prodrome_cli::run;

fn main() -> std::process::ExitCode {
    let run = run(&Cli::parse());
    match &run {
        Ok(outcome) => {
            for line in &outcome.warnings {
                eprintln!("prodrome: {line}");
            }
            if !outcome.text.is_empty() {
                println!("{}", outcome.text);
            }
        }
        Err(error) => eprintln!("prodrome: {error}"),
    }
    std::process::ExitCode::from(Exit::of(&run).code())
}
