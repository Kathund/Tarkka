//! Keeps the comments that weren't sent when their page closes, and puts them back on their lines
//! when it opens again.

use gpui::{App, Context};
use model::{CommentedCode, CommentsOn, UnsentComment};

use super::{
    ReadingView,
    comments::{Code, Comment},
    page_file::PageFile,
    texts::{Moves, Texts},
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
        cx.on_release(Self::keep_unsent).detach();
        self
    }

    /// Runs once the update that closed the page ends. What's still being written becomes a comment.
    fn keep_unsent(&mut self, cx: &mut App) {
        let draft = self.draft(cx);
        self.end_writing(draft);
        let Some(Keeping {
            on,
            waiting: mut unsent,
        }) = self.keeping.take()
        else {
            return;
        };
        let written = std::mem::take(&mut self.comments).into_unsent();
        unsent.extend(written.map(|comment| kept(comment, &self.files)));
        if !unsent.is_empty() {
            (self.projects).update(cx, |projects, _| projects.keep_unsent(on, unsent));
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

fn kept(comment: Comment, files: &[PageFile]) -> UnsentComment {
    let texts = comment.file.and_then(|file| files[file].texts.clone());
    let code = comment.code.zip(texts).map(|(code, texts)| {
        let (old, new) = texts.into_sides();
        CommentedCode {
            lines: code.lines,
            diff: code.diff,
            old,
            new,
        }
    });
    UnsentComment {
        thread: comment.thread,
        code,
        included: comment.included,
    }
}

#[cfg(test)]
mod tests;
