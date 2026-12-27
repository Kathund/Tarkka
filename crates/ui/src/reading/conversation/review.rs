//! Where one person's review of a pull request stands, over the comments they started on its code.

use std::time::SystemTime;

use components::ResolvedRow;
use gpui::{AnyElement, Context, Pixels, SharedString, Window, prelude::*};
use model::{FullPullRequest, Remark, ReviewThread, Verdict};

use super::{Piece, entry::Entry, line_comment::LineComment};
use crate::{reading::ReadingView, view_callback};

pub(super) struct Review {
    pub entry: Entry,
    /// The open ones first.
    pub line_comments: Vec<LineComment>,
    pub resolved_open: bool,
}

impl Review {
    pub fn changed(&mut self) {
        self.entry.state.rewritten();
    }
}

/// One for each reviewer, with the verdict that still counts, and for anyone else with an open
/// comment on the code. The oldest comes first. Takes what they show out of `remarks`.
pub(super) fn reviews(
    full: &FullPullRequest,
    issues: &str,
    remarks: &mut Vec<&Remark>,
) -> Vec<Review> {
    let mut reviews: Vec<Review> = Vec::new();
    for known in &full.pull.reviews {
        let shows = |remark: &&Remark| {
            remark.author == known.by.as_ref() && remark.verdict == Some(known.verdict)
        };
        let remark = remarks.iter().rposition(shows).map(|at| remarks.remove(at));
        let entry = match remark {
            Some(remark) => Entry::new(remark, issues),
            None => Entry::without_words(known.by.clone(), Some(known.verdict), known.at),
        };
        let line_comments = started_by(&known.by, full, issues);
        // GitHub counts replying to a comment as a review too.
        if remark.is_some() || !line_comments.is_empty() {
            reviews.push(Review {
                entry,
                line_comments,
                resolved_open: false,
            });
        }
    }
    for thread in full.threads.iter().filter(|thread| !thread.resolved) {
        let Some((person, at)) = starter(thread) else {
            continue;
        };
        if !reviews.iter().any(|review| review.entry.author == person) {
            let person = SharedString::from(person.to_string());
            reviews.push(Review {
                line_comments: started_by(&person, full, issues),
                entry: Entry::without_words(person, None::<Verdict>, at),
                resolved_open: false,
            });
        }
    }
    reviews.sort_by_key(|review| review.entry.at);
    reviews
}

/// Who wrote the first comment of `thread`, and when.
fn starter(thread: &ReviewThread) -> Option<(&str, SystemTime)> {
    let first = thread.comments.first()?;
    Some((&first.author, first.on_forge.as_ref()?.at))
}

fn started_by(person: &str, full: &FullPullRequest, issues: &str) -> Vec<LineComment> {
    let threads = full.threads.iter();
    let theirs = threads.filter(|thread| starter(thread).is_some_and(|(by, _)| by == person));
    let mut comments: Vec<_> = theirs
        .filter_map(|thread| LineComment::new(thread, issues))
        .collect();
    comments.sort_by_key(|comment| comment.resolved);
    comments
}

impl ReadingView {
    pub(super) fn review_card(
        &self,
        at: usize,
        review: &Review,
        width: Pixels,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let row = |nth: usize| self.line_comment_row((at, nth), review, width, window, cx);
        let open = review.line_comments.iter().filter(|it| !it.resolved);
        let open = open.count();
        let resolved = open..review.line_comments.len();
        let summary = (!resolved.is_empty()).then(|| {
            let toggle = view_callback(cx, move |this: &mut Self, _, cx| {
                this.toggle_resolved(at, cx)
            });
            ResolvedRow::new(
                ("resolved", at),
                resolved.len(),
                review.resolved_open,
                toggle,
            )
            .into_any_element()
        });
        let shown = resolved.filter(|_| review.resolved_open);
        let rows: Vec<_> = (0..open)
            .map(row)
            .chain(summary)
            .chain(shown.map(row))
            .collect();
        self.entry_card(Piece::Review(at), &review.entry, width, cx)
            .rows(rows)
            .into_any_element()
    }

    pub(in crate::reading) fn toggle_resolved(&mut self, at: usize, cx: &mut Context<Self>) {
        self.change_review(at, |it| it.resolved_open = !it.resolved_open, cx);
    }

    pub(super) fn change_review(
        &mut self,
        at: usize,
        change: impl FnOnce(&mut Review),
        cx: &mut Context<Self>,
    ) {
        let overview = self.overview.as_mut();
        if let Some(review) = overview.and_then(|it| it.conversation.reviews.get_mut(at)) {
            change(review);
            review.changed();
        }
        cx.notify();
    }
}
