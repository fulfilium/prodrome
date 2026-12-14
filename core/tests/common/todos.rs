//! A tree of todos as the kernel reads it: each todo is a situation, and
//! each todo that is not done is also an action that raises itself. The laws
//! of the value of a plan and the example `plan_forms` build their kernel
//! input from it.

use std::collections::BTreeMap;

use prodrome::plan::{
    self, mk_outcome, Action, Actions, Bound, Course, Key, Level, Likelihood, Move, Situations,
};

/// A todo that a tree names: done, or live with its own course.
#[derive(Debug, Clone, PartialEq)]
pub enum TodoState {
    Done,
    Live(Course),
}

/// The situations and the actions of a tree of todos.
///
/// A todo that is done has the course `Open(Flat(1))`. A live todo has its
/// course, and its action raises it to the level 1 with the likelihood 1.
/// Where the course is `Missable`, the action has the deadline of the course
/// and the missed level 1, so the course alone holds the missed reading.
pub struct Leaves {
    pub situations: Situations,
    pub actions: Actions,
}

impl Leaves {
    pub fn of(todos: &BTreeMap<Key, TodoState>) -> Leaves {
        let raise = Move {
            bound: Bound::AtLeast { level: Level::ONE },
            likelihood: Likelihood::CERTAIN,
        };
        let mut situations = Situations::new();
        let mut actions = Vec::new();
        for (key, todo) in todos {
            match todo {
                TodoState::Done => {
                    situations.insert(key.clone(), plan::progress(1.0).expect("a progress"));
                }
                TodoState::Live(course) => {
                    let action = match course {
                        Course::Open(_) => Action::Open(BTreeMap::from([(key.clone(), raise)])),
                        Course::Missable { deadline, .. } => Action::Due {
                            deadline: *deadline,
                            moves: BTreeMap::from([(
                                key.clone(),
                                mk_outcome(raise, Level::ONE).expect("a missed level of 1"),
                            )]),
                        },
                    };
                    actions.push((key.clone(), action));
                    situations.insert(key.clone(), course.clone());
                }
            }
        }
        Leaves {
            situations,
            actions: actions.into_iter().collect(),
        }
    }
}
