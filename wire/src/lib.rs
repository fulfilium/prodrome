//! The JSON of a todo's row and of the answer that lists rows.
//!
//! The command line (`prodrome list --json`, `prodrome show --json`) and the
//! WebAssembly module (`entries`, read by the viewer) print rows through this
//! crate. There is one printer, so a program that reads one of them reads the
//! other.
//!
//! - [`Rows`] holds the rows of a DAG at one instant.
//! - [`json_entries`] prints the answer that holds rows, and [`Select`] says
//!   which rows it holds.
//! - [`json_entry`] prints one row (§6.7), and [`json_calls`] its three
//!   keys that name the calls of its function by the names of the store.
//! - [`json_definitions`] prints the names of the bodies of a reading.
//! - [`json_record`] prints one content record, and [`json_literal`] prints
//!   one field of a record.
//!
//! An instant is ISO text, as `fpl::iso` prints it (`2026-09-06T11:32:07`).
//! This crate reads no clock and does no input or output: each function
//! takes values and returns a [`serde_json::Value`].

#![forbid(unsafe_code)]

mod entries;
mod entry;
mod literal;
mod record;
mod rows;

pub use entries::{conflicting_texts, json_entries, Ambiguous, Select};
pub use entry::{json_calls, json_definitions, json_entry, json_path};
pub use literal::json_literal;
pub use record::json_record;
pub use rows::Rows;
