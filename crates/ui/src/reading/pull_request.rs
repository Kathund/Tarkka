//! A pull request that reads its own files, from Git, and puts its threads on their lines.

use std::path::PathBuf;

use gpui::{Context, Entity, Task};
use model::{
    Comparison, ForgeRepository, FullPullRequest, Projects, PullRequestCommits, ReviewThread,
};

use super::{ReadingEvent, ReadingView, Subject, loading::Loading, overview::Overview};

pub(super) struct FromGit {
    /// A worktree of the repository it's open in.
    worktree: PathBuf,
    commits: PullRequestCommits,
    /// These go on the page once its files are there.
    awaited: Vec<ReviewThread>,
    _comparing: Task<()>,
}

impl ReadingView {
    /// Reads the files in `worktree`, downloading them first when its repository lacks them.
    pub fn pull_request(
        full: FullPullRequest,
        repository: &ForgeRepository,
        worktree: PathBuf,
        projects: Entity<Projects>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subject = Subject::PullRequest {
            number: full.pull.number,
            title: full.pull.title.to_string(),
            source: None,
        };
        let mut view = Self::still_reading(subject, projects, cx);
        // One that's a pull request goes on to its page.
        let issues = format!("https://{}/{}/issues/", repository.host, repository.path);
        view.overview = Some(Overview::new(&full, &issues, cx));
        view.comments.issues = Some(issues);
        view.from_git = Some(FromGit {
            worktree,
            commits: PullRequestCommits::new(repository, &full.pull),
            awaited: full.threads,
            _comparing: Task::ready(()),
        });
        cx.subscribe_self(|this, event: &ReadingEvent, cx| match event {
            ReadingEvent::ReadAgain => this.read_from_git(cx),
            ReadingEvent::Shown(document) => {
                if let Some(from_git) = &this.from_git {
                    this.projects.update(cx, |projects, cx| {
                        projects.analyze(&from_git.worktree, document, cx)
                    });
                }
            }
            _ => {}
        })
        .detach();
        view.read_from_git(cx);
        view
    }

    fn read_from_git(&mut self, cx: &mut Context<Self>) {
        self.wait_again(cx);
        let Some(from_git) = &mut self.from_git else {
            return;
        };
        let comparing = self.projects.update(cx, |projects, cx| {
            projects.compare(&from_git.worktree, from_git.commits.clone(), cx)
        });
        from_git._comparing = cx.spawn(async move |this, cx| {
            let compared = comparing.await;
            this.update(cx, |this, cx| match compared {
                Ok(comparison) => this.read_compared(comparison, cx),
                Err(error) => {
                    this.tried_again(true, cx);
                    // Files that are on the page stay.
                    if !matches!(this.loading, Loading::Done { .. }) {
                        this.loading = Loading::Failed(format!("{error:#}").into());
                    }
                    cx.notify();
                }
            })
            .ok();
        });
    }

    fn read_compared(&mut self, comparison: Comparison, cx: &mut Context<Self>) {
        let Some(from_git) = &self.from_git else {
            return;
        };
        let Comparison { source, files } = comparison;
        let paths = files.iter().map(|file| file.path.clone());
        let openings = self.projects.update(cx, |projects, cx| {
            projects.open_files(&from_git.worktree, &source, paths, cx)
        });
        if let Subject::PullRequest { source: known, .. } = &mut self.subject {
            *known = Some(source);
        }
        self.read(files.into_iter().zip(openings).collect(), cx);
    }

    pub(super) fn add_awaited_threads(&mut self, cx: &mut Context<Self>) {
        let awaited = self
            .from_git
            .as_mut()
            .map(|it| std::mem::take(&mut it.awaited));
        if let Some(threads) = awaited.filter(|threads| !threads.is_empty()) {
            self.add_threads(threads, cx);
        }
    }
}

#[cfg(test)]
mod tests;
