//! The text of the path of a loop, as a reader shows it. The command line
//! prints it after `absent: `, and `prodrome-wire` puts it in the key
//! `"text"` of a row's `"loop"`, which the viewer shows. So every reader
//! shows a loop in the same words.

use std::iter;

use crate::node::Prodrome;
use crate::walk::{Path, Read};

/// The words that mark a moved step (`Read::Moved`).
const MOVED: &str = "read at another time";

impl Path {
    /// The path as a reader in `home` reads it, and the revise that ends the
    /// loop. For a loop of two same-instant steps:
    ///
    /// ```text
    /// on a loop: a → b → a; to end the loop, revise a or b to remove its reference
    /// ```
    ///
    /// Each arrow is a step to the todo that a reference names, and the last
    /// arrow returns to the first todo. A todo is named as
    /// [`Node::shown_from`](crate::fpl::Node::shown_from) names it. A
    /// same-instant step is the arrow alone. A moved step adds `(read at
    /// another time)`: its reference reads the next todo at another instant,
    /// so every spec that the next todo has had counts.
    ///
    /// The todos to revise are the todo at the start of each step, up to and
    /// including the first moved step. A revise of one of them that removes
    /// the reference of its step from its current spec ends the loop. After
    /// the first moved step, every step is moved, and its reference can be
    /// in an earlier spec of its todo, which a revise does not remove.
    #[must_use]
    pub fn shown_from(&self, home: &Prodrome) -> String {
        let steps: String = self
            .steps
            .iter()
            .map(|step| match step.read {
                Read::SameInstant => format!(" → {}", step.to.shown_from(home)),
                Read::Moved => format!(" → {} ({MOVED})", step.to.shown_from(home)),
            })
            .collect();
        let reach = self
            .steps
            .iter()
            .position(|step| matches!(step.read, Read::Moved))
            .map_or(self.steps.len(), |first| first + 1);
        let revise: Vec<String> = iter::once(&self.from)
            .chain(self.steps.iter().map(|step| &step.to))
            .take(reach)
            .map(|node| node.shown_from(home))
            .collect();
        format!(
            "on a loop: {}{steps}; to end the loop, revise {} to remove its reference",
            self.from.shown_from(home),
            one_of(&revise)
        )
    }
}

/// Names as a choice: `a`, `a or b`, `a, b or c`.
fn one_of(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} or {last}", init.join(", ")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::Node;
    use crate::walk::Step;

    fn path(from: &str, steps: &[(&str, Read)]) -> Path {
        Path {
            from: Node::new(Prodrome::Legacy, from),
            steps: steps
                .iter()
                .map(|(to, read)| Step {
                    to: Node::new(Prodrome::Legacy, *to),
                    read: *read,
                })
                .collect(),
        }
    }

    /// Before the first moved step, each todo of the path is one to revise;
    /// after it, none is.
    #[test]
    fn the_todos_to_revise_end_at_the_first_moved_step() {
        let home = Prodrome::Legacy;
        let shown = |from, steps: &[(&str, Read)]| path(from, steps).shown_from(&home);
        assert_eq!(
            shown("p", &[("p", Read::SameInstant)]),
            "on a loop: p → p; to end the loop, revise p to remove its reference"
        );
        assert_eq!(
            shown(
                "a",
                &[
                    ("b", Read::SameInstant),
                    ("c", Read::SameInstant),
                    ("a", Read::SameInstant)
                ]
            ),
            "on a loop: a → b → c → a; to end the loop, revise a, b or c to remove its reference"
        );
        assert_eq!(
            shown(
                "a",
                &[
                    ("b", Read::SameInstant),
                    ("c", Read::Moved),
                    ("a", Read::Moved)
                ]
            ),
            "on a loop: a → b → c (read at another time) → a (read at another time); \
             to end the loop, revise a or b to remove its reference"
        );
    }
}
