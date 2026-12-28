//! Copies the ticked comments for an agent.

use components::COPIED_FOR;
use gpui::{ClipboardItem, Context};
use model::ReviewPlace;

use super::{
    super::{
        ReadingView,
        comments::Comment,
        prompt::{Asked, prompt},
        snippet::{diff_text, numbers, snippet},
    },
    Copying,
};
use crate::change_after;

impl ReadingView {
    pub(super) fn prompt_for(&self, comments: &[&Comment]) -> String {
        let asked: Vec<_> = comments
            .iter()
            .map(|comment| {
                let rows = self.comment_rows(comment);
                let texts = comment
                    .file
                    .and_then(|file| self.files[file].texts.as_ref());
                let diff = match (&comment.thread.place, rows.clone().zip(texts)) {
                    (ReviewPlace::Outdated(diff), _) => diff.clone(),
                    (_, Some((rows, texts))) => diff_text(&snippet(&self.lines, rows), texts),
                    _ => String::new(),
                };
                Asked {
                    path: comment.thread.path.to_string_lossy().into_owned(),
                    lines: rows.and_then(|rows| numbers(&self.lines, rows)),
                    place: &comment.thread.place,
                    diff,
                    comments: &comment.thread.comments,
                }
            })
            .collect();
        prompt(&self.subject, self.lists_sent(), None, &asked)
    }

    pub(super) fn copy(&mut self, what: Copying, cx: &mut Context<Self>) {
        let comments = match what {
            Copying::Included => self.included(),
            Copying::Open => {
                let open = self.comment_list.chosen;
                open.and_then(|id| self.comments.get(id))
                    .into_iter()
                    .collect()
            }
        };
        if comments.is_empty() {
            return;
        }
        let text = self.prompt_for(&comments);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        let copied: Vec<_> = comments.iter().map(|comment| comment.id).collect();
        for id in copied {
            if let Some(comment) = self.comments.get_mut(id) {
                comment.copied = true;
            }
        }
        self.mark_pending(cx);
        let done = change_after(
            COPIED_FOR,
            |view: &mut Self| view.comment_list.copied = None,
            cx,
        );
        self.comment_list.copied = Some((what, done));
        cx.notify();
    }

    /// Shows what the ticked comments would be copied as in place of the list, or the list again.
    pub(in crate::reading) fn show_prompt(&mut self, cx: &mut Context<Self>) {
        let list = &mut self.comment_list;
        list.prompt_open = !list.prompt_open;
        list.reveal = list.chosen.is_some();
        cx.notify();
    }
}
