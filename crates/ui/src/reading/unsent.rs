//! Keeps the comments that weren't sent when their page closes, and puts them back on their lines
//! when it opens again.

use gpui::{App, Context};
use model::{CommentedCode, CommentsOn, UnsentComment, UnsentPage};

use super::{
    ReadingView, Subject,
    comments::{Code, Comment, your_thread},
    page_file::PageFile,
    texts::{Moves, Texts},
    uncopied,
};

/// What the page keeps its unsent comments under.
pub(super) struct Keeping {
    on: CommentsOn,
    /// Those from when it was open before, until its files are there.
    waiting: Vec<UnsentComment>,
}

impl ReadingView {
    /// Brings back the comments that weren't sent when `on` was open before, and keeps them again
    /// when it closes.
    pub fn keeps_unsent(mut self, on: CommentsOn, cx: &mut Context<Self>) -> Self {
        let waiting = (self.projects).update(cx, |projects, _| projects.take_unsent(&on));
        self.keeping = Some(Keeping { on, waiting });
        uncopied::opened(cx);
        // Runs once the update that closed the page ends.
        cx.on_release(|this, cx| {
            if let Some(page) = this.unsent_page(cx) {
                this.projects
                    .update(cx, |projects, _| projects.keep_unsent(page));
            }
        })
        .detach();
        self
    }

    /// Whether its comments are still there when it opens again.
    pub(super) fn is_kept(&self) -> bool {
        self.keeping.is_some()
    }

    /// What would be lost with the page, where what's still being written counts as a comment.
    /// `None` when that's nothing.
    pub(super) fn unsent_page(&self, cx: &App) -> Option<UnsentPage> {
        let keeping = self.keeping.as_ref()?;
        let mut comments = keeping.waiting.clone();
        comments.extend(self.comments.unsent().map(|comment| self.kept(comment)));
        comments.extend(self.kept_draft(cx));
        (!comments.is_empty()).then(|| UnsentPage {
            on: keeping.on.clone(),
            title: match &self.subject {
                Subject::PullRequest { title, .. } | Subject::Commit { title, .. } => title.clone(),
                Subject::Uncommitted => String::new(),
            },
            comments,
        })
    }

    /// The comment being changed when nothing is typed to take its place.
    fn kept_draft(&self, cx: &App) -> Option<UnsentComment> {
        let writing = self.writing.as_ref()?;
        match self.draft(cx).filter(|draft| !draft.text.is_empty()) {
            Some(draft) => Some(UnsentComment {
                code: self.commented_code(Some(writing.pick().file), draft.code.as_ref()),
                thread: your_thread(draft.path, draft.lines, draft.text),
                included: true,
                copied: false,
            }),
            None => writing.was().map(|was| self.kept(was)),
        }
    }

    fn kept(&self, comment: &Comment) -> UnsentComment {
        UnsentComment {
            thread: comment.thread.clone(),
            code: self.commented_code(comment.file, comment.code.as_ref()),
            included: comment.included,
            copied: comment.copied,
        }
    }

    fn commented_code(&self, file: Option<usize>, code: Option<&Code>) -> Option<CommentedCode> {
        let (old, new) = self.files[file?].texts.clone()?.into_sides();
        let code = code?;
        Some(CommentedCode {
            lines: code.lines.clone(),
            diff: code.diff.clone(),
            old,
            new,
        })
    }

    /// Call it once every comment that isn't sent was copied. One still being written can change
    /// yet, so it doesn't count as copied.
    pub(super) fn all_copied(&mut self) {
        for unsent in self.keeping.iter_mut().flat_map(|it| &mut it.waiting) {
            unsent.copied = true;
        }
        let was = self.writing.as_mut().and_then(|writing| writing.was_mut());
        for comment in self.comments.iter_mut().chain(was) {
            comment.copied = true;
        }
    }

    /// Call it once the files are on the page. What changed since can have moved a comment's
    /// lines, or replaced them. One on a file that couldn't be read waits until it is.
    pub(super) fn restore_unsent(&mut self, cx: &mut Context<Self>) {
        let Some(keeping) = &mut self.keeping else {
            return;
        };
        let files = &self.files;
        let placed = std::mem::take(&mut keeping.waiting)
            .into_iter()
            .map(|unsent| {
                let on = |file: &PageFile| file.file.change.path == unsent.thread.path;
                (files.iter().position(on), unsent)
            });
        let (unreadable, restored): (Vec<_>, Vec<_>) = placed
            .partition(|(file, _)| file.is_some_and(|file| files[file].file.failed.is_some()));
        keeping.waiting = unreadable.into_iter().map(|(_, unsent)| unsent).collect();
        if restored.is_empty() {
            return;
        }
        let mut on_files = Vec::new();
        for (file, unsent) in restored {
            let comments = &mut self.comments;
            let comment = comments.add_unsent(file, unsent.thread, unsent.included);
            comment.copied = unsent.copied;
            let Some(code) = unsent.code else {
                continue;
            };
            comment.code = Some(Code {
                lines: code.lines,
                diff: code.diff,
            });
            let Some(file) = file else {
                comment.outdate();
                continue;
            };
            let from = Texts::new(code.old, code.new);
            let to = self.files[file].texts.clone().unwrap_or_default();
            comment.follow_lines(&Moves::new(from, to), &mut self.files[file], cx);
            on_files.push(file);
        }
        self.lay_out();
        self.judge_comments(|file| on_files.contains(&file), cx);
    }
}

#[cfg(test)]
mod tests;
