//! The question about comments that were neither sent nor copied, which the app only keeps until it
//! quits.

use components::{DialogComments, WarningDialog};
use gpui::{App, Context, SharedString, Window};
use model::{CommentsOn, UnsentPage, short_sha};

use super::Quitting;
use crate::{
    popover::PopoverHost,
    reading::{commented_place, copy_uncopied, uncopied},
    root::Tarkka,
    view_callback,
};

impl Tarkka {
    /// Gives whether there are any to ask about.
    pub(super) fn ask_about_comments(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let asks = !uncopied(&self.projects, cx).is_empty();
        if asks {
            self.ask_before_quitting(Quitting::Comments, window, cx);
        }
        asks
    }

    /// The window stays open, since on some systems what's on the clipboard goes with the app.
    fn copy_comments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = count(&uncopied(&self.projects, cx));
        copy_uncopied(&self.projects, cx);
        PopoverHost::<Quitting>::close_popover(self, window, cx);
        self.ask_before_quitting(Quitting::Copied(count), window, cx);
    }

    /// `None` when there are none to ask about.
    pub(super) fn comments_dialog(&self, cx: &mut Context<Self>) -> Option<WarningDialog> {
        let pages = uncopied(&self.projects, cx);
        let (title, them, copy) = match count(&pages) {
            0 => return None,
            1 => (
                "Copy your comment before quitting?".into(),
                "it",
                "Copy as prompt".into(),
            ),
            2 => (
                "Copy 2 comments before quitting?".into(),
                "them",
                "Copy both as prompt".into(),
            ),
            count => (
                format!("Copy {count} comments before quitting?"),
                "them",
                format!("Copy all {count} as prompt"),
            ),
        };
        let text = format!("Tarkka only keeps {them} until it quits.");
        let comments = pages.iter().map(|page| DialogComments {
            on: self.reviewed(page, cx),
            comments: lines_and_texts(page),
        });
        let dialog = WarningDialog::new("quit", title, "", text, copy)
            .comments("Not sent or copied:", comments.collect::<Vec<_>>())
            .on_confirm(view_callback(cx, Self::copy_comments))
            .on_discard("Don't copy", |window, _| window.remove_window());
        Some(dialog)
    }

    /// Names what the comments of `page` are on.
    fn reviewed(&self, page: &UnsentPage, cx: &App) -> SharedString {
        match &page.on {
            CommentsOn::PullRequest { number, .. } => format!("#{number} {}", page.title),
            CommentsOn::Changes { worktree, source } => {
                let place = self.place(worktree, cx);
                match source.commit() {
                    Some(sha) => format!("Commit {} in {place}", short_sha(sha)),
                    None => format!("Uncommitted changes in {place}"),
                }
            }
        }
        .into()
    }
}

pub(super) fn copied_dialog(count: usize) -> WarningDialog {
    let (title, theyre) = match count {
        1 => ("Quit now that your comment is copied?".into(), "It's"),
        2 => ("Quit now that both are copied?".into(), "They're"),
        count => (format!("Quit now that all {count} are copied?"), "They're"),
    };
    let text =
        format!("{theyre} on your clipboard as one prompt. Paste it somewhere before you quit.");
    WarningDialog::new("quit", title, "", text, "Quit")
        .on_confirm(|window, _| window.remove_window())
}

fn count(pages: &[UnsentPage]) -> usize {
    pages.iter().map(|page| page.comments.len()).sum()
}

fn lines_and_texts(page: &UnsentPage) -> Vec<(SharedString, SharedString)> {
    let comments = page.comments.iter().map(|comment| {
        let said = comment.thread.comments.iter();
        let words = said.flat_map(|comment| comment.text.split_whitespace());
        let text = words.collect::<Vec<_>>().join(" ");
        (commented_place(comment).into(), text.into())
    });
    comments.collect()
}
