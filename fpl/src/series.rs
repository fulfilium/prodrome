//! The reading of the tree of an objective over an interval, as the knots of
//! a line (SPEC §7.6). A knot holds [`Objective::reading`] at its instant.
//! This file finds the instants: the bends of the tree, from the bends of the
//! level of each situation.

use std::collections::BTreeSet;

use prodrome_term::term::{Expanded, ExpandedF};

use crate::breaks::{self, Breaks, Series};
use crate::fpl::{fulfillment, Closed, Env, Instant};
use crate::goal::{Goal, Seen, Situation, FLOOR};
use crate::node::Prodrome;
use crate::plan::{key_of_leaf, Key, Objective, Plan};

/// A line between two cuts, where the readings and the courses of a goal are
/// exact.
enum Line<'g> {
    /// What somebody saw, as the term reads.
    Saw(&'g Closed),
    /// The goal without the cost of its open work, by one reading, before the
    /// limit 1.
    Full(&'g Goal, &'g Seen),
    /// What a todo leaves of the goal.
    Leaves(&'g Key, f64),
    Level(f64),
}

impl Objective<'_> {
    /// The knots of [`Objective::reading`] under `plan` over `[from, to]`.
    ///
    /// `env_at` gives the history of a prodrome as it was believed at an
    /// instant. The knots are exact where each term that the reading reads is
    /// exact and no two of the readings and the todos of a goal move at the
    /// same time, because the product of two lines is not a line. Otherwise
    /// they hold the samples of [`breaks::series_knots`] too. A
    /// jump of a situation's level has a knot on each side in both cases.
    ///
    /// For a tree that is one todo that no cost names, the knots are those of
    /// [`breaks::series_knots`] on its term.
    #[must_use]
    pub fn reading_series(
        &self,
        plan: &Plan,
        from: Instant,
        to: Instant,
        env_at: impl Fn(&Prodrome, Instant) -> Env,
    ) -> Series {
        let prodromes: BTreeSet<&Prodrome> = self
            .situations
            .keys()
            .chain(self.todos.keys())
            .map(|key| &key.prodrome)
            .collect();
        let breaks = self.breaks(self.tree, plan, from, to);
        breaks::drawn(breaks, from, to, |at| {
            let envs: Vec<(Prodrome, Env)> = prodromes
                .iter()
                .map(|prodrome| ((*prodrome).clone(), env_at(prodrome, at)))
                .collect();
            let envs: Vec<(Prodrome, &Env)> = envs
                .iter()
                .map(|(prodrome, env)| (prodrome.clone(), env))
                .collect();
            Objective {
                envs: &envs,
                ..*self
            }
            .reading(plan, at)
        })
    }

    /// The breakpoints of the reading of `tree` under `plan`.
    fn breaks(&self, tree: &Expanded, plan: &Plan, from: Instant, to: Instant) -> Breaks {
        match tree.out() {
            ExpandedF::Kernel(layer) => {
                let mut jumps = Vec::new();
                let layer = layer.map(|child| {
                    let breaks = self.breaks(child, plan, from, to);
                    jumps.extend_from_slice(&breaks.jumps);
                    (child, breaks)
                });
                // Only exact children are read, and they read no history.
                let mut whole = breaks::local(layer, &|child, at| {
                    Objective {
                        tree: child,
                        ..*self
                    }
                    .reading(plan, at)
                });
                // A layer that is sampled, such as a mean of members that
                // move, has no breakpoints of its own. It can jump where a
                // member jumps, so those instants get their knots.
                if !whole.exact {
                    whole.jumps.extend(jumps);
                }
                whole
            }
            ExpandedF::Ref { store, entity } => key_of_leaf(store.as_deref(), entity)
                .map_or_else(Breaks::default, |key| {
                    self.level_breaks(&key, plan, from, to)
                }),
            ExpandedF::Unexpanded(_) => Breaks::default(),
        }
    }

    /// The breakpoints of the level of `situation` under `plan`.
    fn level_breaks(&self, situation: &Key, plan: &Plan, from: Instant, to: Instant) -> Breaks {
        let mut whole = match self.situations.get(situation) {
            None | Some(Situation::Settled) => Breaks::default(),
            Some(Situation::Todo(term)) => breaks::breakpoints(&term.normalize()),
            Some(Situation::Goal(goal)) => self.goal_breaks(goal, plan, from, to),
        };
        whole.jumps.extend(self.done(plan, situation));
        whole
    }

    /// The breakpoints of the level of `goal`.
    fn goal_breaks(&self, goal: &Goal, plan: &Plan, from: Instant, to: Instant) -> Breaks {
        let seen = goal
            .seen()
            .iter()
            .map(|seen| breaks::breakpoints(&seen.term.normalize()));
        let todos = goal
            .costs()
            .keys()
            .filter_map(|todo| Some(self.todos.get(todo)?.breakpoints(self.done(plan, todo))));
        let mut whole: Breaks = seen.chain(todos).sum();
        if !whole.exact {
            return whole;
        }
        // An exact term reads no history.
        let none = Env::new();
        let read = |line: &Line, at: Instant| match line {
            Line::Saw(term) => fulfillment(term, at, &none),
            Line::Full(goal, seen) => seen.full(at, self.given_up(goal, at), &none),
            Line::Leaves(todo, left) => Some(self.leaves(plan, todo, *left, at)),
            Line::Level(level) => Some(*level),
        };
        let saw: Vec<Line> = goal
            .seen()
            .iter()
            .map(|seen| Line::Saw(&seen.term))
            .collect();
        let leaves: Vec<Line> = goal
            .costs()
            .iter()
            .map(|(todo, left)| Line::Leaves(todo, *left))
            .collect();
        let full: Vec<Line> = goal
            .seen()
            .iter()
            .map(|seen| Line::Full(goal, seen))
            .chain([Line::Level(1.0)])
            .collect();
        // Between two breakpoints each reading and each todo is a line. The
        // level bends where a reading crosses the floor, and where a reading
        // without the cost of the open work crosses 1 or another such reading.
        // A reading without that cost is a line only between two crossings of
        // the floor. The cuts go beyond the window, because a `Least` over
        // this situation reads it between two breakpoints, and they can lie
        // outside the window.
        let cuts = |whole: &Breaks| -> Vec<(Instant, Instant)> {
            let cuts: BTreeSet<Instant> = [from, to]
                .into_iter()
                .chain(whole.slopes.iter().chain(&whole.jumps).copied())
                .collect();
            cuts.iter()
                .copied()
                .zip(cuts.iter().copied().skip(1))
                .collect()
        };
        for (start, end) in cuts(&whole) {
            let middle = start + (end - start) / 2;
            let moves = |line: &Line| read(line, start) != read(line, middle);
            let moving = usize::from(saw.iter().any(moves))
                + leaves.iter().filter(|line| moves(line)).count();
            whole.exact &= moving < 2;
            for seen in goal.seen() {
                let pair = [Line::Saw(&seen.term), Line::Level(FLOOR)];
                whole
                    .slopes
                    .extend(breaks::crossings(&pair, &read, start, end));
            }
        }
        for (start, end) in cuts(&whole) {
            whole
                .slopes
                .extend(breaks::crossings(&full, &read, start, end));
        }
        whole
    }
}
