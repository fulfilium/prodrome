//! The commands of `docs/guide-a-store-you-can-share-later.md`, run in order
//! in one fresh directory, so that the guide cannot drift from the CLI.
//!
//! Each `console` block of the guide is read as a session. A line that
//! begins with `$ ` is a command, and a line that ends with ` \` continues
//! on the next line. The lines after a command, up to the next command, are
//! its output. A `prodrome` command runs through `Cli::try_parse_from` and
//! `run`, as in `verbs.rs`; any other command runs under `sh` in the same
//! directory. Where the guide shows an output, the command must print
//! exactly that. Where it shows none, the command must succeed, and its
//! output is not compared, because a write prints the names of new objects,
//! and each new store has a new genesis.
//!
//! This file holds one test, because the test changes the process's
//! working directory, so that the guide's relative paths name the fresh
//! directory.

use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Parser;
use prodrome_cli::command::Cli;
use prodrome_cli::run;

const GUIDE: &str = include_str!("../../docs/guide-a-store-you-can-share-later.md");

/// One command of the guide, with the output that the guide shows for it.
#[derive(Debug)]
struct Step {
    line: usize,
    command: String,
    shown: Vec<String>,
}

/// Every command of every `console` block, in order.
fn steps(text: &str) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    let mut inside = false;
    let mut continued = false;
    for (index, line) in text.lines().enumerate() {
        if line.starts_with("```") {
            inside = line == "```console";
            continued = false;
            continue;
        }
        if !inside {
            continue;
        }
        let (body, more) = match line.strip_suffix(" \\") {
            Some(body) => (body, true),
            None => (line, false),
        };
        if continued {
            let step = steps
                .last_mut()
                .expect("a continued line follows a command");
            step.command.push(' ');
            step.command.push_str(body.trim());
        } else if let Some(command) = body.strip_prefix("$ ") {
            steps.push(Step {
                line: index + 1,
                command: command.to_owned(),
                shown: Vec::new(),
            });
        } else {
            let step = steps.last_mut().expect("an output line follows a command");
            step.shown.push(line.to_owned());
        }
        continued = more;
    }
    steps
}

/// The words of a command, with double quotes grouping words. The guide
/// writes no other shell syntax in a `prodrome` command.
fn words(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quoted = false;
    let mut started = false;
    for c in command.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                started = true;
            }
            ' ' if !quoted => {
                if started {
                    words.push(std::mem::take(&mut word));
                    started = false;
                }
            }
            c => {
                word.push(c);
                started = true;
            }
        }
    }
    assert!(!quoted, "an unclosed quote in {command:?}");
    if started {
        words.push(word);
    }
    words
}

/// The command's output, and whether it succeeded.
fn perform(dir: &Path, command: &str) -> (String, bool) {
    let argv = words(command);
    if argv.first().map(String::as_str) == Some("prodrome") {
        let cli = Cli::try_parse_from(&argv).unwrap_or_else(|e| panic!("{command}: {e}"));
        match run(&cli) {
            Ok(outcome) => (outcome.text, outcome.ok),
            Err(e) => (e.to_string(), false),
        }
    } else {
        let out = Command::new("sh")
            .arg("-c")
            .arg(command)
            .current_dir(dir)
            .output()
            .unwrap_or_else(|e| panic!("{command}: sh does not run: {e}"));
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (text, out.status.success())
    }
}

fn fresh() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prodrome-guide-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a fresh directory");
    dir
}

#[test]
fn every_command_of_the_guide_prints_what_the_guide_shows() {
    let steps = steps(GUIDE);
    assert!(steps.len() > 10, "the guide's commands are read");
    let dir = fresh();
    std::env::set_current_dir(&dir).expect("the fresh directory");
    for step in &steps {
        let (text, ok) = perform(&dir, &step.command);
        if step.shown.is_empty() {
            assert!(ok, "line {}: `{}` failed:\n{text}", step.line, step.command);
        } else {
            assert_eq!(
                text.trim_end().lines().collect::<Vec<_>>(),
                step.shown,
                "line {}: `{}`",
                step.line,
                step.command
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}
