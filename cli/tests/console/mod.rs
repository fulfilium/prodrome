//! The `console` blocks of a document, read as sessions and run, so that the
//! document cannot drift from the CLI.
//!
//! A line that begins with `$ ` is a command, and a line that ends with
//! ` \` continues on the next line. The lines after a command, up to the
//! next command, are its output. A `prodrome` command runs through
//! `Cli::try_parse_from` and `run`, as in `verbs.rs`. `cd DIR` and `export
//! NAME=VALUE` change the working directory and the environment of the
//! process, as they change those of a reader's shell. Any other command runs
//! under `sh`, and so does a filter that a `prodrome` command gives its output
//! to with ` | `. [`check`] runs each step in order.
//! Where the document shows an output, the command must print exactly that.
//! Where it shows none, the command must succeed, and its output is not
//! compared, because a write prints the names of new objects.

use std::io::Write;
use std::process::{Command, Stdio};

use clap::Parser;
use prodrome_cli::command::Cli;
use prodrome_cli::run;

/// One command of a document, with the output that the document shows for it.
#[derive(Debug)]
pub struct Step {
    pub line: usize,
    pub command: String,
    pub shown: Vec<String>,
}

/// Every command of every `console` block of `text`, in order.
pub fn steps(text: &str) -> Vec<Step> {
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

/// The words of a command, with double quotes grouping words. A document
/// writes no other shell syntax in a `prodrome` command, except a filter.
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

/// The command's output, and whether it succeeded. The output of a refused
/// `prodrome` command is the line that the binary writes on the standard
/// error. The output does not hold a warning of a command that succeeds.
pub fn perform(command: &str) -> (String, bool) {
    if let Some(dir) = command.strip_prefix("cd ") {
        return match std::env::set_current_dir(dir) {
            Ok(()) => (String::new(), true),
            Err(e) => (e.to_string(), false),
        };
    }
    if let Some((name, value)) = command
        .strip_prefix("export ")
        .and_then(|setting| setting.split_once('='))
    {
        std::env::set_var(name, value);
        return (String::new(), true);
    }
    if let Some((first, filter)) = command
        .split_once(" | ")
        .filter(|_| command.starts_with("prodrome "))
    {
        let (text, ok) = perform(first);
        assert!(ok, "{first}: {text}");
        return filtered(filter, &text);
    }
    let argv = words(command);
    if argv.first().map(String::as_str) == Some("prodrome") {
        let cli = Cli::try_parse_from(&argv).unwrap_or_else(|e| panic!("{command}: {e}"));
        match run(&cli) {
            Ok(outcome) => (outcome.text, outcome.ok),
            Err(e) => (format!("prodrome: {e}"), false),
        }
    } else {
        let out = Command::new("sh")
            .arg("-c")
            .arg(command)
            .output()
            .unwrap_or_else(|e| panic!("{command}: sh does not run: {e}"));
        let mut text = String::from_utf8_lossy(&out.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&out.stderr));
        (text, out.status.success())
    }
}

/// What the shell command `filter` prints of `text`, and whether it succeeded.
fn filtered(filter: &str, text: &str) -> (String, bool) {
    let mut child = Command::new("sh")
        .args(["-c", filter])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{filter}: sh does not run: {e}"));
    let mut input = child.stdin.take().expect("the input is a pipe");
    writeln!(input, "{text}").expect("the filter reads");
    drop(input);
    let out = child.wait_with_output().expect("the filter ends");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    (text, out.status.success())
}

/// Run each step of `steps` in the working directory of the process, and
/// compare each shown output with what the command prints.
///
/// # Panics
///
/// A command whose output differs from the shown output, or a command with
/// no shown output that fails.
pub fn check(steps: &[Step]) {
    for step in steps {
        let (text, ok) = perform(&step.command);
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
}
