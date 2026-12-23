//! The reading of the tree of an objective over an interval, as the knots of
//! a line (SPEC §7.6). A knot holds [`Objective::reading`] at its instant.
//! This file finds the instants: the bends of the tree, from the bends of the
//! level of each situation.

use std::collections::BTreeSet;

use prodrome_term::term::{Expanded, ExpandedF};

use crate::breaks::{self, Breaks, Series};
use crate::course::Course;
use crate::fpl::{Env, Instant};
use crate::node::Prodrome;
use crate::plan::{key_of_leaf, Key, Objective, Plan};
use crate::timeline::Timeline;

/// A line between two cuts: the course of a situation, or a fixed level.
#[derive(Clone, Copy)]
enum Line<'c> {
    Course(&'c Course),
    Level(f64),
}

impl Line<'_> {
    fn read(self, at: Instant) -> Option<f64> {
        match self {
            // The course of an exact situation reads no history.
            Line::Course(course) => course.answer(at, &Env::new()).reading(),
            Line::Level(level) => Some(level),
        }
    }
}

impl Objective<'_> {
    /// The knots of [`Objective::reading`] under `plan` over `[from, to]`.
    ///
    /// `env_at` gives the history of a prodrome as it was believed at an
    /// instant. The knots are exact where each term that the reading reads is
    /// exact and no action that recurs closes a share of a situation.
    /// Otherwise they hold the samples of [`breaks::series_knots`] too. A
    /// jump of a situation's level has a knot on each side in both cases.
    ///
    /// For a tree that is one situation, the knots and their values follow
    /// the same rules as [`breaks::series_knots`] on the term of its course,
    /// and they are the same knots where no action moves the situation.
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
            .chain(self.actions.iter().map(|(key, _)| key))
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
                        tree: *child,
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
        let (Some(course), Some(timeline)) = (
            self.situations.get(situation),
            Timeline::new(self, situation, from),
        ) else {
            return Breaks::default();
        };
        let mut whole = course.breakpoints();
        for happening in timeline.happenings(plan) {
            whole.slopes.push(happening.instant());
            whole.jumps.push(happening.from);
        }
        for (term, done) in timeline.recurrences(plan) {
            let mut state = breaks::breakpoints(term);
            state.jumps.extend(done);
            state.exact = false;
            whole = [whole, state].into_iter().sum();
        }
        if !whole.exact {
            return whole;
        }
        // Between two cuts the course is a line, and the changes that the
        // level counts stay the same. So the level bends only where the
        // course reaches one of the bends of those changes. The cuts go
        // beyond the window, because a `Least` over this situation reads it
        // between two breakpoints, and they can lie outside the window.
        let cuts: BTreeSet<Instant> = [from, to]
            .into_iter()
            .chain(whole.slopes.iter().chain(&whole.jumps).copied())
            .collect();
        for (start, end) in cuts.iter().zip(cuts.iter().skip(1)) {
            let middle = *start + (*end - *start) / 2;
            let Some(timeline) = Timeline::new(self, situation, middle) else {
                continue;
            };
            for level in timeline.bends(plan) {
                let lines = [Line::Course(course), Line::Level(level)];
                whole.slopes.extend(breaks::crossings(
                    &lines,
                    &|line, at| line.read(at),
                    *start,
                    *end,
                ));
            }
        }
        whole
    }
}
