//! One pull request on its forge: reading it, and the comments in the person's review that they
//! haven't sent, which it keeps saving there whether a page shows them or not.

use std::{collections::HashSet, mem, time::Duration};

use anyhow::Result;
use futures::channel::oneshot;
use gpui::{App, Context, Task};

pub use self::pending::{NotSaved, PendingComment, PendingId};
use self::pending::{Step, There};
use crate::{
    Backend, CommentsOn, Failure, ForgeBackend, ForgeProblem, ForgeRepository, FullPullRequest,
    NewComment, PullRequest, UnsentComment, UnsentPage, WriteProblem, clock, queue::Queue,
};

mod pending;

/// How long until a comment is tried again by itself once the forge couldn't be reached.
pub const SAVE_AGAIN_AFTER: Duration = Duration::from_secs(30);

/// Every failure is held for the badge without a toast, so show it.
pub struct ForgePullRequest {
    backend: Backend<dyn ForgeBackend>,
    repository: ForgeRepository,
    /// As it was read last.
    pull: PullRequest,
    /// The calls take turns, so a read has everything that was written before it.
    queue: Queue,
    /// In the order they were written or read.
    pending: Vec<PendingComment>,
    next: usize,
}

enum Answer {
    /// What the forge has of the comment now.
    Has(Option<There>),
    Read(Box<FullPullRequest>),
}

impl ForgePullRequest {
    /// `pull` is what's known of it until it's read.
    pub(crate) fn new(
        backend: Backend<dyn ForgeBackend>,
        repository: ForgeRepository,
        pull: PullRequest,
    ) -> Self {
        Self {
            backend,
            repository,
            pull,
            queue: Queue::default(),
            pending: Vec::new(),
            next: 0,
        }
    }

    pub fn repository(&self) -> &ForgeRepository {
        &self.repository
    }

    pub(crate) fn is(&self, repository: &ForgeRepository, number: usize) -> bool {
        self.repository == *repository && self.pull.number == number
    }

    /// Its newest commit when it was read last.
    pub fn head(&self) -> &str {
        &self.pull.head_commit
    }

    /// As [`ForgeBackend::comment_reach`] says.
    pub fn comment_reach(&self) -> usize {
        self.backend.known(ForgeBackend::comment_reach)
    }

    /// Leaves out those that are being deleted.
    pub fn pending(&self) -> impl Iterator<Item = &PendingComment> {
        self.pending.iter().filter(|comment| !comment.deleted)
    }

    pub fn comments_on(&self) -> CommentsOn {
        CommentsOn::PullRequest {
            repository: self.repository.clone(),
            number: self.pull.number,
        }
    }

    /// The comments that would be lost with the app, without the ones that are `being_changed`.
    pub fn unsaved(&self, being_changed: Vec<PendingId>) -> UnsentPage {
        let unsaved = self.pending().filter(|comment| !comment.is_saved());
        let unsaved = unsaved.filter(|comment| !being_changed.contains(&comment.id));
        UnsentPage {
            on: self.comments_on(),
            title: self.pull.title.to_string(),
            comments: unsaved.map(|comment| comment.unsent.clone()).collect(),
        }
    }

    /// Reads everything about it. The comments that aren't sent are in [`Self::pending`] from then
    /// on instead of its threads.
    pub fn read(&mut self, cx: &mut Context<Self>) -> Task<Result<FullPullRequest>> {
        let (answer, answered) = oneshot::channel();
        self.queue.push(
            async move |this, cx| {
                let Ok(reading) = this.update(cx, |this, cx| this.call_read(cx)) else {
                    return;
                };
                let read = reading.await;
                let read = this.update(cx, |this, cx| {
                    let full = this.take_pending(read?);
                    let failed = |comment: &PendingComment| {
                        (comment.failed.as_ref()).is_some_and(|failed| !failed.deleting)
                    };
                    this.run_all(failed, cx);
                    cx.notify();
                    Ok(full)
                });
                if let Ok(read) = read {
                    answer.send(read).ok();
                }
            },
            cx,
        );
        cx.spawn(async move |_, _| answered.await?)
    }

    /// Has `unsent` as the comment `id`, or as a new one when that's gone. Its lines are those of
    /// `commit`, unless it hasn't `moved` since it was last here.
    pub fn put(
        &mut self,
        id: Option<PendingId>,
        mut unsent: UnsentComment,
        commit: String,
        moved: bool,
        cx: &mut Context<Self>,
    ) -> PendingId {
        let known = id.and_then(|id| self.find(id));
        let id = match known {
            Some(comment) => {
                if moved {
                    comment.commit = commit;
                } else {
                    unsent.thread.place = comment.unsent.thread.place.clone();
                }
                comment.unsent = unsent;
                comment.deleted = false;
                comment.id
            }
            None => self.add(unsent, commit, None),
        };
        self.try_again(id, cx);
        id
    }

    pub fn delete(&mut self, id: PendingId, cx: &mut Context<Self>) {
        if let Some(comment) = self.find(id) {
            comment.deleted = true;
        }
        self.try_again(id, cx);
    }

    /// Tries to save a comment that couldn't be.
    pub fn try_again(&mut self, id: PendingId, cx: &mut Context<Self>) {
        if let Some(comment) = self.find(id) {
            comment.failed = None;
        }
        self.run(id, cx);
        cx.notify();
    }

    /// Notes which comments are ticked and which were copied, in that order.
    pub fn mark(
        &mut self,
        marks: impl IntoIterator<Item = (PendingId, bool, bool)>,
        cx: &mut Context<Self>,
    ) {
        for (id, included, copied) in marks {
            if let Some(comment) = self.find(id) {
                comment.unsent.included = included;
                comment.unsent.copied = copied;
            }
        }
        cx.notify();
    }

    pub fn mark_all_copied(&mut self, cx: &mut Context<Self>) {
        for comment in &mut self.pending {
            comment.unsent.copied = true;
        }
        cx.notify();
    }

    fn find(&mut self, id: PendingId) -> Option<&mut PendingComment> {
        self.pending.iter_mut().find(|comment| comment.id == id)
    }

    fn add(&mut self, unsent: UnsentComment, commit: String, there: Option<There>) -> PendingId {
        let id = PendingId(self.next);
        self.next += 1;
        self.pending.push(PendingComment {
            id,
            unsent,
            commit,
            there,
            maybe: None,
            deleted: false,
            running: false,
            failed: None,
        });
        id
    }

    fn run_all(&mut self, which: impl Fn(&PendingComment) -> bool, cx: &mut Context<Self>) {
        let which = self.pending.iter().filter(|comment| which(comment));
        for id in which.map(|comment| comment.id).collect::<Vec<_>>() {
            self.run(id, cx);
        }
    }

    /// Calls the forge until it has the comment as it is here by then, or a call fails.
    fn run(&mut self, id: PendingId, cx: &mut Context<Self>) {
        let Some(comment) = self.find(id).filter(|comment| !comment.running) else {
            return;
        };
        comment.running = true;
        self.queue.push(
            async move |this, cx| {
                while let Ok(Some((sent, call))) = this.update(cx, |this, cx| this.next(id, cx)) {
                    let answer = call.await;
                    this.update(cx, |this, cx| this.answered(id, sent, answer, cx))
                        .ok();
                }
            },
            cx,
        );
    }

    /// `None` once there's nothing left to do. Gives how the comment is now too, since it can
    /// change before there's an answer.
    fn next(
        &mut self,
        id: PendingId,
        cx: &mut Context<Self>,
    ) -> Option<(NewComment, Task<Result<Answer>>)> {
        let comment = self.find(id).filter(|comment| comment.running)?;
        let sent = comment.here();
        if comment.maybe.is_some() {
            let read = self.call_read(cx);
            let read = cx.spawn(async move |_, _| Ok(Answer::Read(Box::new(read.await?))));
            return Some((sent, read));
        }
        let (step, commit) = (comment.step(), comment.commit.clone());
        let Some(step) = step else {
            self.settle(id, cx);
            return None;
        };
        const FAILED: &str = "Couldn't save your comment";
        let call = match step {
            Step::Impossible => Task::ready(Err(WriteProblem::NoPlace.into())),
            Step::Save | Step::Move(_)
                if sent.lines.is_some() && commit != self.pull.head_commit =>
            {
                Task::ready(Err(WriteProblem::NewerCommits.into()))
            }
            Step::Save => {
                let (pull, new) = (self.pull.id.clone(), sent.clone());
                self.call(
                    FAILED,
                    move |forge| {
                        let there = There::of(&forge.save_comment(&pull, &commit, &new)?);
                        Ok(Answer::Has(there.map(|it| There { said: new, ..it })))
                    },
                    cx,
                )
            }
            Step::Edit(there) => self.call(
                FAILED,
                move |forge| {
                    forge.edit_comment(&there.id, &there.said.text)?;
                    Ok(Answer::Has(Some(there)))
                },
                cx,
            ),
            Step::Move(there) | Step::Delete(there) => self.call(
                "Couldn't delete your comment",
                move |forge| {
                    forge.delete_comment(&there)?;
                    Ok(Answer::Has(None))
                },
                cx,
            ),
        };
        Some((sent, call))
    }

    fn answered(
        &mut self,
        id: PendingId,
        sent: NewComment,
        answer: Result<Answer>,
        cx: &mut Context<Self>,
    ) {
        match answer {
            Ok(Answer::Has(there)) => {
                if let Some(comment) = self.find(id) {
                    comment.there = there;
                }
            }
            Ok(Answer::Read(full)) => {
                self.take_pending(*full);
            }
            Err(error) => self.fail(id, sent, error, cx),
        }
    }

    fn fail(
        &mut self,
        id: PendingId,
        sent: NewComment,
        error: anyhow::Error,
        cx: &mut Context<Self>,
    ) {
        let Some(comment) = self.find(id) else {
            return;
        };
        match error.downcast_ref() {
            // It was deleted on the forge, so it's saved as a new one.
            Some(WriteProblem::Gone) if comment.there.take().is_some() => return,
            Some(WriteProblem::Unanswered) => {
                comment.maybe.get_or_insert(sent);
            }
            _ => {}
        }
        // Deleting it was undone meanwhile, or it was deleted before it was ever saved.
        if comment.is_saved() {
            return;
        }
        let deleting = mem::take(&mut comment.deleted);
        // Deleting something later, once it's back on the page, would come as a surprise.
        let wait = again_after(&error).filter(|_| !deleting);
        let again = wait.map(|wait| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update(cx, |this, cx| this.run(id, cx)).ok();
            })
        });
        comment.running = false;
        comment.failed = Some(NotSaved {
            error,
            deleting,
            unsure: comment.maybe.is_some(),
            again,
        });
        cx.notify();
    }

    /// The forge has the comment as it is here, or no longer has one that was deleted.
    fn settle(&mut self, id: PendingId, cx: &mut Context<Self>) {
        if let Some(comment) = self.find(id) {
            comment.running = false;
            comment.failed = None;
        }
        (self.pending).retain(|comment| comment.id != id || !comment.deleted);
        cx.notify();
        // The forge can be reached.
        let waits = |comment: &PendingComment| {
            (comment.failed.as_ref()).is_some_and(|failed| failed.again.is_some())
        };
        self.run_all(waits, cx);
    }

    /// Takes the comments that aren't sent out of `full`. The forge's word goes for each one that
    /// has nothing left to save.
    fn take_pending(&mut self, mut full: FullPullRequest) -> FullPullRequest {
        self.pull = full.pull.clone();
        let is_pending = |thread: &_| There::of(thread).is_some_and(|there| there.pending);
        let (pending, threads): (Vec<_>, Vec<_>) = full.threads.into_iter().partition(is_pending);
        full.threads = threads;
        let read = pending.into_iter();
        let mut read: Vec<_> = read
            .filter_map(|thread| Some((There::of(&thread)?, thread)))
            .collect();
        let known = self.pending.iter().filter_map(|it| it.there.as_ref());
        let known: HashSet<_> = known.map(|there| there.id.clone()).collect();
        let head = &self.pull.head_commit;
        self.pending.retain_mut(|comment| {
            let was_saved = comment.is_saved();
            let maybe = comment.maybe.take();
            let at = read.iter().position(|(there, _)| match &comment.there {
                Some(mine) => there.id == mine.id,
                None => !known.contains(&there.id) && maybe.as_ref() == Some(&there.said),
            });
            let Some((there, thread)) = at.map(|at| read.remove(at)) else {
                comment.there = None;
                return !(was_saved || comment.deleted);
            };
            if was_saved && (there.said != comment.here() || comment.commit != *head) {
                comment.unsent.thread = thread;
                comment.unsent.code = None;
                comment.commit.clone_from(head);
            }
            comment.there = Some(there);
            true
        });
        for (there, thread) in read {
            let unsent = UnsentComment {
                thread,
                code: None,
                included: true,
                copied: false,
                changes: None,
            };
            self.add(unsent, full.pull.head_commit.clone(), Some(there));
        }
        full
    }

    fn call_read(&self, cx: &mut App) -> Task<Result<FullPullRequest>> {
        let (repository, number) = (self.repository.clone(), self.pull.number);
        self.call(
            "Couldn't read the pull request",
            move |forge| forge.pull_request(&repository, number),
            cx,
        )
    }

    fn call<T: Send + 'static>(
        &self,
        failure: &'static str,
        work: impl FnOnce(&(dyn ForgeBackend + 'static)) -> Result<T> + Send + 'static,
        cx: &mut App,
    ) -> Task<Result<T>> {
        self.backend.call(Failure::quiet(failure), work, cx)
    }
}

/// `None` when trying again by itself wouldn't help.
fn again_after(error: &anyhow::Error) -> Option<Duration> {
    if let Some(WriteProblem::Unanswered) = error.downcast_ref() {
        return Some(SAVE_AGAIN_AFTER);
    }
    match error.downcast_ref()? {
        ForgeProblem::Offline => Some(SAVE_AGAIN_AFTER),
        ForgeProblem::RateLimited { until, .. } => {
            let left = until.duration_since(clock::now()).unwrap_or_default();
            Some(left.max(SAVE_AGAIN_AFTER))
        }
        _ => None,
    }
}

#[cfg(any(test, feature = "fixtures"))]
mod samples;
