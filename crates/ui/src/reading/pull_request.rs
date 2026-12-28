//! A pull request that reads itself: its files from Git, and what was said about it from its forge.

use std::{path::PathBuf, time::SystemTime};

use anyhow::Result;
use gpui::{App, Context, Entity, Task};
use model::{
    CommentsOn, Comparison, LivePullRequest, Projects, PullRequest, PullRequestCommits,
    PullRequestSummary, ReviewThread, Unread,
};

use super::{ReadingEvent, ReadingView, Subject, loading::Loading, overview::Overview};
use crate::sign_in::{SignIn, StepEnded};

pub(super) struct Reader {
    pub forge: Entity<LivePullRequest>,
    /// A worktree of the repository it's open in.
    worktree: PathBuf,
    /// The ones its files are read from.
    pub commits: PullRequestCommits,
    pub sign_in: Entity<SignIn>,
    /// These go on the page once its files are there.
    awaited: Vec<ReviewThread>,
    /// Whether the forge hasn't answered yet.
    asking: bool,
    _reading: Task<()>,
}

impl Reader {
    fn compare(&self, projects: &Entity<Projects>, cx: &mut App) -> Task<Result<Comparison>> {
        projects.update(cx, |projects, cx| {
            projects.compare(&self.worktree, self.commits.clone(), cx)
        })
    }
}

impl ReadingView {
    /// Shows what the list knows of it, `pull`, until `forge` has the rest. Reads the files in
    /// `worktree`, downloading them first when its repository lacks them.
    pub fn pull_request(
        pull: PullRequestSummary,
        forge: Entity<LivePullRequest>,
        worktree: PathBuf,
        projects: Entity<Projects>,
        sign_in: Entity<SignIn>,
        cx: &mut Context<Self>,
    ) -> Self {
        let subject = Subject::PullRequest {
            number: pull.number,
            title: pull.title.to_string(),
            source: None,
        };
        let repository = forge.read(cx).repository().clone();
        let on = CommentsOn::PullRequest {
            repository: repository.clone(),
            number: pull.number,
        };
        let mut view = Self::still_reading(subject, projects, cx).keeps_unsent(on, cx);
        // One that's a pull request goes on to its page.
        let issues = format!("https://{}/{}/issues/", repository.host, repository.path);
        view.comments.issues = Some(issues);
        cx.observe(&forge, |this, _, cx| this.show_pending(cx))
            .detach();
        cx.observe(&sign_in, |this, _, cx| this.explain_again(cx))
            .detach();
        cx.subscribe(&sign_in, |this, _, _: &StepEnded, cx| {
            if let Some(Unread::Problem(_)) = this.unread() {
                this.read_itself(cx);
            }
        })
        .detach();
        view.reader = Some(Reader {
            forge,
            commits: PullRequestCommits::new(&repository, &pull),
            worktree,
            sign_in,
            awaited: Vec::new(),
            asking: false,
            _reading: Task::ready(()),
        });
        view.overview = Some(Overview::opening(pull, cx));
        cx.subscribe_self(|this, event: &ReadingEvent, cx| match event {
            ReadingEvent::ReadAgain => this.read_itself(cx),
            ReadingEvent::Shown(document) => {
                if let Some(reader) = &this.reader {
                    this.projects.update(cx, |projects, cx| {
                        projects.analyze(&reader.worktree, document, cx)
                    });
                }
            }
            _ => {}
        })
        .detach();
        view.read_itself(cx);
        view
    }

    fn read_itself(&mut self, cx: &mut Context<Self>) {
        self.wait_again(cx);
        self.start_reading(cx);
    }

    /// Asks the forge and Git at once, or only Git when the forge has answered. Does nothing while
    /// the forge is being asked.
    fn start_reading(&mut self, cx: &mut Context<Self>) {
        let opening = self.is_opening();
        let Some(reader) = self.reader.as_mut().filter(|reader| !reader.asking) else {
            return;
        };
        reader.asking = opening;
        let asking = opening.then(|| reader.forge.update(cx, |forge, cx| forge.read(cx)));
        let mut comparing = reader.compare(&self.projects, cx);
        reader._reading = cx.spawn(async move |this, cx| {
            if let Some(asking) = asking {
                let answer = asking.await;
                let opened = this.update(cx, |this, cx| {
                    if let Some(reader) = &mut this.reader {
                        reader.asking = false;
                    }
                    match answer {
                        Ok(full) => {
                            this.wait_again(cx);
                            if let Some(newer) = this.opened(full, cx) {
                                comparing = newer;
                            }
                            true
                        }
                        Err(error) => {
                            this.failed(error, cx);
                            false
                        }
                    }
                });
                if !opened.unwrap_or(false) {
                    return;
                }
            }
            let compared = comparing.await;
            this.update(cx, |this, cx| match compared {
                Ok(comparison) => this.read_compared(comparison, cx),
                Err(error) => this.failed(error, cx),
            })
            .ok();
        });
    }

    fn failed(&mut self, error: anyhow::Error, cx: &mut Context<Self>) {
        self.tried_again(true, cx);
        // Files that are on the page stay.
        if !matches!(self.loading, Loading::Done { .. }) {
            self.loading = Loading::Failed(error.into());
        }
        cx.notify();
    }

    /// Why it couldn't be read, while nothing but what the list knows of it is here.
    pub fn unread(&self) -> Option<&Unread> {
        match &self.loading {
            Loading::Failed(why) => Some(why),
            _ => None,
        }
    }

    /// Reads it again if the forge refused and may not anymore, for when someone comes back to it.
    /// Why it refused stays until it answers, since nobody asked for this.
    pub fn read_if_unread(&mut self, now: SystemTime, cx: &mut Context<Self>) {
        if let Some(Unread::Problem(problem)) = self.unread()
            && problem.may_be_over(now)
        {
            self.start_reading(cx);
        }
    }

    /// Draws why it couldn't be read again, since what that depends on changed.
    pub fn explain_again(&mut self, cx: &mut Context<Self>) {
        if self.unread().is_some()
            && let Some(overview) = &mut self.overview
        {
            overview.measure_again();
            cx.notify();
        }
    }

    /// Shows everything about it. When commits were pushed since the list was read, this compares
    /// those instead.
    pub(super) fn opened(
        &mut self,
        full: PullRequest,
        cx: &mut Context<Self>,
    ) -> Option<Task<Result<Comparison>>> {
        if let Subject::PullRequest { title, .. } = &mut self.subject {
            *title = full.pull.title.to_string();
        }
        let issues = self.comments.issues.as_deref().unwrap_or_default();
        self.overview = Some(Overview::new(&full, issues, cx));
        cx.notify();
        let reader = self.reader.as_mut()?;
        reader.awaited = full.threads;
        let commits = PullRequestCommits::new(reader.forge.read(cx).repository(), &full.pull);
        (commits != reader.commits).then(|| {
            reader.commits = commits;
            reader.compare(&self.projects, cx)
        })
    }

    fn read_compared(&mut self, comparison: Comparison, cx: &mut Context<Self>) {
        let Some(reader) = &self.reader else {
            return;
        };
        let Comparison { source, files } = comparison;
        let paths = files.iter().map(|file| file.path.clone());
        let openings = self.projects.update(cx, |projects, cx| {
            projects.open_files(&reader.worktree, &source, paths, cx)
        });
        if let Subject::PullRequest { source: known, .. } = &mut self.subject {
            *known = Some(source);
        }
        self.read(files.into_iter().zip(openings).collect(), cx);
    }

    pub(super) fn add_awaited_threads(&mut self, cx: &mut Context<Self>) {
        let reader = self.reader.as_mut();
        let awaited = reader.map(|it| std::mem::take(&mut it.awaited));
        if let Some(threads) = awaited.filter(|threads| !threads.is_empty()) {
            self.add_threads(threads, cx);
        }
    }
}

#[cfg(test)]
mod tests;
