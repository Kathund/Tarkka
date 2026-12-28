//! Whether there's a Git to use, and what waits to open until there is.

use std::mem;

use gpui::{Context, Task};

use super::{Projects, recent::Reopen};
use crate::{Failure, GitProblem};

/// What the last look for Git found.
#[derive(Default)]
pub(super) struct GitCheck {
    problem: Option<GitProblem>,
    /// What launch had to open while there was no Git to open it with.
    waiting: Vec<Reopen>,
}

impl Projects {
    /// Why no Git can be used, as of the last [`Self::check_git`].
    pub fn git_problem(&self) -> Option<&GitProblem> {
        self.git_check.problem.as_ref()
    }

    /// Looks for a Git to use, then opens what waited for one.
    pub fn check_git(&mut self, cx: &mut Context<Self>) -> Task<()> {
        let failure = Failure::quiet("Couldn't look for Git");
        let looking = self.git.call(failure, |git| Ok(git.problem()), cx);
        cx.spawn(async move |this, cx| {
            let Ok(problem) = looking.await else {
                return;
            };
            let waited = this.update(cx, |this, cx| {
                let found = problem.is_none();
                if this.git_check.problem != problem {
                    this.git_check.problem = problem;
                    cx.notify();
                }
                match found {
                    true => mem::take(&mut this.git_check.waiting),
                    false => Vec::new(),
                }
            });
            for reopen in waited.unwrap_or_default() {
                let Ok(opening) = this.update(cx, |this, cx| this.reopen(reopen, cx)) else {
                    return;
                };
                // The backend reports a failure.
                opening.await.ok();
            }
        })
    }

    /// Has `reopens` wait when there's no Git to open them with, and otherwise gives them back.
    pub(super) fn wait_for_git(&mut self, reopens: Vec<Reopen>) -> Vec<Reopen> {
        match self.git_problem() {
            Some(_) => {
                self.git_check.waiting = reopens;
                Vec::new()
            }
            None => reopens,
        }
    }
}
