//! The readings of a schema's history (SPEC §6), on the DAG of
//! `prodrome-dag`, the terms of `prodrome-term` and the evaluator of
//! `prodrome-fpl`, and their instances for the todo schema of
//! `prodrome-todo`. This crate reads no store.
//!
//! - Ask: a schema implements the traits of [`schema`]: [`schema::Price`],
//!   [`schema::History`], [`schema::Bind`] and [`schema::Row`].
//! - Price: [`fold::price`], [`fold::flatten`], [`fold::env`] and
//!   [`fold::link_specs`].
//! - List: [`view::entries`] and [`view::list_order`]; the one list of
//!   several stores, [`join::group`] and [`join::list`]; what a todo waits
//!   on, [`waits::on`].
//! - Plan: [`groups::Plan`] reads the groups of a set of stores, and the price
//!   of each open todo under an objective, a group of any store.
//!   [`groups::Groups`] reads the groups, the groups above each todo and the
//!   root of each store from the terms in force alone.
//! - Goal: [`goal::spec_of`] reads the spec of a goal as its writer wrote it,
//!   and [`goal::revised`] changes the own reading of a goal and keeps the
//!   work linked to it.
//! - Write: [`link::write`] gives the events that write the effects of a todo as a
//!   link and a course, and [`link::movers`] reads the effects in force.
//! - Context: [`context::context`] reads the entries on the groups above a todo
//!   of one store, nearest first, and [`context::cut`] drops the farthest of them.
//! - Name: [`names::Names`] reads the names of the bodies of each prodrome
//!   under a policy, and [`words`] prints a call by its name, for the
//!   command line, the wire and the viewer.
//! - Open: a store of todos is opened at the todo schema composed with the
//!   schema of definitions; [`sides::Sided`] gives a reader the todo side's
//!   nodes and the bodies of each prodrome.
//!
//! [`todo`](mod@todo) implements the four traits for the todo schema.
//! The private module `declared` implements [`schema::Price`],
//! [`schema::History`] and [`schema::Bind`] for an event of a declared
//! schema, so that an entity whose registers hold terms is a node of the
//! set of stores that a link reads.
//! `prodrome-core` re-exports each module of this crate at the same path.

pub mod context;
mod declared;
pub mod fold;
pub mod goal;
pub mod groups;
pub mod join;
pub mod link;
pub mod names;
pub mod schema;
pub mod sides;
pub mod todo;
pub mod view;
pub mod waits;
pub mod words;
