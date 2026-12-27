//! One thing someone said about a pull request as a whole, and how it shows.

use std::time::SystemTime;

use components::{Said, Thread};
use gpui::{App, ElementId, Pixels, SharedString, prelude::*};
use markdown::Document;
use model::{Remark, Verdict};
use theme::ActiveTheme;

use crate::{
    age::age_or_now, reading::thread_state::ThreadState, review_mark::mark, written::Written,
};

pub(in crate::reading) struct Entry {
    pub author: SharedString,
    pub at: SystemTime,
    pub written: Written,
    pub state: ThreadState,
    /// Whether a click opens and folds it. What a bot says is folded at first.
    pub folds: bool,
    verdict: Option<Verdict>,
}

impl Entry {
    /// `issues` is what the address of a number such as `#12` starts with.
    pub fn new(remark: &Remark, issues: &str) -> Self {
        let folds = remark.by_bot && !remark.text.trim().is_empty();
        Self {
            author: remark.author.clone().into(),
            at: remark.at,
            written: Written::new(Document::comment_in(&remark.text, issues)),
            state: ThreadState::new(!folds),
            folds,
            verdict: remark.verdict,
        }
    }

    /// For a review with nothing but its line comments.
    pub fn without_words(author: SharedString, verdict: Option<Verdict>, at: SystemTime) -> Self {
        Self {
            author,
            at,
            written: Written::new(Document::default()),
            state: ThreadState::new(true),
            folds: false,
            verdict,
        }
    }

    /// Starts as one line, unless that's all there is to it.
    pub fn folded(mut self) -> Self {
        self.folds = !self.written.document.blocks.is_empty();
        self.state = ThreadState::new(!self.folds);
        self
    }

    pub fn said(&self, now: SystemTime) -> Said {
        let said = self.state.said(0, self.author.clone(), &self.written);
        said.age(age_or_now(now, self.at))
    }

    /// Its verdict has a color only while it `counts`.
    pub fn thread(
        &self,
        id: impl Into<ElementId>,
        counts: bool,
        now: SystemTime,
        width: Pixels,
        cx: &App,
    ) -> Thread {
        Thread::new(id, [self.said(now)], width)
            .open(self.state.is_open())
            .when_some(self.verdict.map(mark), |thread, mark| {
                let colors = &cx.theme().colors;
                let icon = mark.icon(colors);
                let icon = match counts {
                    true => icon,
                    false => icon.color(colors.text_muted),
                };
                thread.mark(icon, mark.deed())
            })
    }
}
