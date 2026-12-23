//! The book in `docs/book/`, run from its front to its back as a reader runs
//! it: the commands of each chapter in order (see `console/mod.rs` for how a
//! block is read), and each curve against its image (`curve/mod.rs`).
//!
//! Every chapter starts in one directory, the reader's directory for the
//! book, and makes its own stores there. The contents page comes first,
//! because it sets the reader's name. A number with three decimals in the
//! text of a chapter is a number that the program printed, so it must stand
//! in an output of the same chapter. An image that differs from what the
//! library draws fails the test. To write the images again, set
//! `PRODROME_DRAW_BOOK`, and look at each image that changed:
//!
//! ```console
//! $ PRODROME_DRAW_BOOK=1 cargo test --locked -p prodrome-cli --test book
//! ```
//!
//! This file holds one test, because the test changes the working directory
//! and the environment of the process.

mod console;
mod curve;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The contents page, and then each chapter in the order of its number.
fn pages(book: &Path) -> Vec<PathBuf> {
    let mut chapters: Vec<PathBuf> = std::fs::read_dir(book)
        .expect("the directory of the book")
        .map(|entry| entry.expect("a file of the book").path())
        .filter(|path| path.extension().is_some_and(|end| end == "md"))
        .filter(|path| !path.ends_with("README.md"))
        .collect();
    chapters.sort();
    std::iter::once(book.join("README.md"))
        .chain(chapters)
        .collect()
}

/// The numbers of `text` with three decimals, such as `0.289`.
fn printed(text: &str) -> BTreeSet<&str> {
    text.split(|c: char| !(c.is_ascii_digit() || c == '.'))
        .map(|number| number.trim_end_matches('.'))
        .filter(|number| {
            number
                .split_once('.')
                .is_some_and(|(_, decimals)| decimals.len() == 3)
        })
        .collect()
}

/// `text` without its fenced blocks.
fn prose(text: &str) -> String {
    text.split("```").step_by(2).collect()
}

#[test]
fn the_book_prints_and_draws_what_it_shows() {
    let book = Path::new(env!("CARGO_MANIFEST_DIR")).join("../docs/book");
    let book = book.canonicalize().expect("the book");
    let draw = std::env::var_os("PRODROME_DRAW_BOOK").is_some();
    let desk = std::env::temp_dir().join(format!("prodrome-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&desk);
    std::fs::create_dir_all(&desk).expect("a fresh directory");
    let mut drawn = BTreeSet::new();
    for page in pages(&book) {
        println!("{}", page.display());
        std::env::set_current_dir(&desk).expect("the fresh directory");
        let text = std::fs::read_to_string(&page).expect("the page");
        let steps = console::steps(&text);
        let outputs: String = steps
            .iter()
            .flat_map(|step| &step.shown)
            .map(|line| format!("{line}\n"))
            .collect();
        let prose = prose(&text);
        let unshown: Vec<&str> = printed(&prose)
            .difference(&printed(&outputs))
            .copied()
            .collect();
        assert!(
            unshown.is_empty(),
            "the text names {unshown:?}, and no output of the chapter shows them"
        );
        let mut rest = steps.as_slice();
        for drawing in curve::drawings(&text) {
            let (before, after) =
                rest.split_at(rest.partition_point(|step| step.line < drawing.line));
            console::check(before);
            rest = after;
            let image = book.join(&drawing.file);
            let svg = drawing.svg();
            if draw {
                std::fs::write(&image, &svg).expect("the image is written");
            }
            assert!(
                std::fs::read_to_string(&image).is_ok_and(|held| held == svg),
                "line {}: {} is not the curve that the library draws; run this test with PRODROME_DRAW_BOOK=1 and look at the image",
                drawing.line,
                drawing.file
            );
            assert!(drawn.insert(image), "{} is drawn twice", drawing.file);
        }
        console::check(rest);
    }
    let held: BTreeSet<PathBuf> = std::fs::read_dir(book.join("curves"))
        .expect("the images")
        .map(|entry| entry.expect("an image").path())
        .collect();
    assert_eq!(held, drawn, "each image is a curve of a page");
    std::env::set_current_dir(&book).expect("a directory that stays");
    let _ = std::fs::remove_dir_all(&desk);
}
