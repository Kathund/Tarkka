//! The project's pull requests in its view: the list its remotes lead to, and when that's read
//! again.

use std::{collections::HashSet, path::PathBuf};

use gpui::{AppContext as _, Context, Entity, Subscription};
use model::{Changes, PullRequestList, PullRequestLists};

use super::{Panel, ProjectView, shown_worktree::ShownWorktree};
use crate::pull_requests::{self, Finder, Page};

pub(super) struct PullRequestPage {
    pub finder: Entity<Finder>,
    pub page: Entity<Page>,
    _following: [Subscription; 2],
}

impl ProjectView {
    /// Shows the page, reading the list when it's old, or answers that it can't without a forge.
    pub(super) fn show_pull_requests(&mut self, cx: &mut Context<Self>) {
        let Some(list) = listed(&self.worktree, cx) else {
            let answer = Panel::PullRequests;
            (self.rail).update(cx, |rail, cx| rail.answer_unwired(answer, cx));
            return;
        };
        match &self.pull_requests {
            Some(shown) => (shown.finder).update(cx, |finder, cx| finder.set_list(list, cx)),
            None => {
                let project = self.worktree.project;
                let finder = cx.new(|cx| Finder::new(list, Some(project), cx));
                self.make_pull_requests(finder, cx);
            }
        }
        (self.rail).update(cx, |rail, cx| rail.show(Panel::PullRequests, cx));
        self.catch_up_pull_requests(cx);
        cx.notify();
    }

    /// Reads the list again if it's old and on screen.
    pub(super) fn catch_up_pull_requests(&self, cx: &mut Context<Self>) {
        if self.panel(cx) == Panel::PullRequests
            && let Some(shown) = &self.pull_requests
        {
            let list = shown.finder.read(cx).list().clone();
            let now = self.worktree.projects.read(cx).now();
            list.update(cx, |list, cx| list.read_if_old(now, cx));
        }
    }

    pub(super) fn make_pull_requests(&mut self, finder: Entity<Finder>, cx: &mut Context<Self>) {
        let projects = self.worktree.projects.clone();
        let (panel, page) = pull_requests::views(finder.clone(), projects.clone(), cx);
        (self.rail).update(cx, |rail, _| rail.set_pull_requests(panel.into()));
        let following = [
            cx.observe(&projects, |view, _, cx| view.follow_remotes(cx)),
            cx.observe(&self.worktree.state, |view, _, cx| view.follow_branch(cx)),
        ];
        self.pull_requests = Some(PullRequestPage {
            finder,
            page,
            _following: following,
        });
        self.follow_branch(cx);
    }

    /// Adding a remote can lead to another list.
    fn follow_remotes(&mut self, cx: &mut Context<Self>) {
        let (Some(shown), Some(list)) = (&self.pull_requests, listed(&self.worktree, cx)) else {
            return;
        };
        if *shown.finder.read(cx).list() != list {
            (shown.finder).update(cx, |finder, cx| finder.set_list(list, cx));
            self.catch_up_pull_requests(cx);
        }
    }

    fn follow_branch(&mut self, cx: &mut Context<Self>) {
        let state = self.worktree.state.read(cx);
        let (Some(shown), Some(changes)) = (&self.pull_requests, state.changes()) else {
            return;
        };
        let files = branch_files(changes);
        (shown.finder).update(cx, |finder, cx| finder.set_branch_files(files, cx));
    }
}

fn listed(
    worktree: &ShownWorktree,
    cx: &mut Context<ProjectView>,
) -> Option<Entity<PullRequestList>> {
    let project = worktree.projects.read(cx).project(worktree.project)?;
    let remotes = project.repository.identity.remotes.clone();
    let lists = PullRequestLists::global(cx);
    lists.update(cx, |lists, cx| lists.of(&remotes, cx))
}

/// The files changed since the base, committed or not. A merge's are other people's.
fn branch_files(changes: &Changes) -> HashSet<PathBuf> {
    let commits = changes.commits.iter().filter(|commit| !commit.merge);
    let files = commits.flat_map(|commit| commit.files.iter());
    let files = files.chain(&changes.uncommitted);
    files.map(|file| file.path.clone()).collect()
}
