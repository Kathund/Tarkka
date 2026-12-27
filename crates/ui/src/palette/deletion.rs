//! What the trash on a row of the `worktree:` or `stash:` list deletes, and what that would
//! discard.

use std::path::{Path, PathBuf};

use gpui::{App, SharedString};
use model::{Checkout, Loss, Operation, ProjectId, Projects};

use super::{Action, PaletteEvent};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// The linked worktree at `folder`, named as its row is: after its branch.
    Worktree {
        folder: PathBuf,
        name: SharedString,
    },
    Branch(SharedString),
    /// By its sha.
    Stash(SharedString),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deletion {
    pub project: ProjectId,
    pub target: Target,
    /// Whether Git may discard work to do it, such as uncommitted files or unmerged commits.
    pub loss: Loss,
    /// What the trash's tooltip says while it asks. `None` when the row's marks already say what
    /// goes.
    pub cost: Option<SharedString>,
}

impl Deletion {
    /// `shown` is what the window shows. Only a linked worktree other than the one shown, a local
    /// branch other than the base, or a stash can be deleted. A branch has no trash until the
    /// commits its base lacks are counted.
    pub(super) fn of(
        projects: &Projects,
        shown: Option<(ProjectId, &Path)>,
        action: &Action,
        cx: &App,
    ) -> Option<Self> {
        let (project, target, loss, cost) = match action {
            Action::Emit(PaletteEvent::Open {
                project,
                worktree: Some(folder),
                ..
            }) => {
                let repository = &projects.project(*project)?.repository;
                let mut worktrees = repository.worktrees.iter();
                let worktree = worktrees.find(|it| &it.path == folder)?;
                if shown? == (*project, folder.as_path()) {
                    return None;
                }
                let name = worktree.head.name();
                let (loss, cost) = match projects.nothing_at_stake(worktree, cx) {
                    true => (
                        Loss::Refuse,
                        Some("Deletes its folder, with any ignored files".into()),
                    ),
                    false => (Loss::Accept, None),
                };
                let folder = folder.clone();
                (project, Target::Worktree { folder, name }, loss, cost)
            }
            Action::Emit(PaletteEvent::AddWorktree {
                project,
                checkout: Checkout::Existing(branch),
                ..
            }) => {
                let unmerged = projects.unmerged(*project)?;
                let (loss, cost) = match (&unmerged.base, unmerged.commits.get(branch)) {
                    (Some(base), _) if base == branch => return None,
                    (Some(_), None) => (
                        Loss::Refuse,
                        "Deletes no commits, since it's merged".to_owned(),
                    ),
                    (Some(base), Some(1)) => (
                        Loss::Accept,
                        format!("Deletes 1 commit that isn't in {base}"),
                    ),
                    (Some(base), Some(commits)) => (
                        Loss::Accept,
                        format!("Deletes {commits} commits that aren't in {base}"),
                    ),
                    (None, _) => (
                        Loss::Accept,
                        "Deletes commits no base branch is known to have".to_owned(),
                    ),
                };
                (
                    project,
                    Target::Branch(branch.clone()),
                    loss,
                    Some(cost.into()),
                )
            }
            Action::Emit(PaletteEvent::Stashed(_, sha)) => (
                &shown?.0,
                Target::Stash(sha.clone()),
                Loss::Accept,
                Some("Discards its changes".into()),
            ),
            _ => return None,
        };
        Some(Self {
            project: *project,
            target,
            loss,
            cost,
        })
    }

    /// Whether both delete the same thing, whatever it would discard by now.
    pub(super) fn same_target(&self, other: &Self) -> bool {
        self.project == other.project && self.target == other.target
    }

    /// Runs once at a time. `None` for a stash, since the Changes panel drops it.
    pub(super) fn operation(&self, projects: &Projects) -> Option<Operation> {
        Some(match &self.target {
            Target::Worktree { folder, .. } => Operation::RemoveWorktree {
                folder: folder.clone(),
            },
            Target::Branch(branch) => Operation::DeleteBranch {
                root: projects.project(self.project)?.repository.root.clone(),
                branch: branch.clone(),
            },
            Target::Stash(_) => return None,
        })
    }

    pub(super) fn running(&self, projects: &Projects) -> bool {
        (self.operation(projects)).is_some_and(|operation| projects.running(&operation))
    }
}

#[cfg(test)]
mod tests;
