//! A store in a new directory, and the commands of the program on it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use clap::Parser;
use prodrome_cli::command::Cli;
use prodrome_cli::run;

static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The path of a store that does not exist yet.
pub fn fresh() -> PathBuf {
    std::env::temp_dir().join(format!(
        "prodrome-work-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ))
}

/// What the command `args` prints on the store `root`, or its refusal.
pub fn answer(root: &Path, args: &[&str]) -> Result<String, String> {
    let mut argv: Vec<String> = vec!["prodrome".to_owned()];
    argv.extend(args.iter().map(|arg| (*arg).to_owned()));
    argv.extend(["--store".to_owned(), root.display().to_string()]);
    run(&Cli::try_parse_from(argv).expect("the arguments parse"))
        .map(|outcome| outcome.text)
        .map_err(|refused| refused.to_string())
}

/// What the write `args` of `ada` at `at` prints.
pub fn write(root: &Path, at: &str, args: &[&str]) -> String {
    let args = [args, &["--actor", "ada", "--at", at]].concat();
    answer(root, &args).expect("the verb answers")
}
