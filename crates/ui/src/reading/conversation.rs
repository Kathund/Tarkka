//! What was said about a pull request as a whole, oldest first, at the end of its overview.

use std::collections::BTreeSet;

use components::{Button, ButtonStyle, IconName, Part, RemarkCard, ReviewMark, Said};
use gpui::{AnyElement, Context, Div, Pixels, div, prelude::*};
use markdown::Document;
use model::{FullPullRequest, Remark, ReviewThread, Verdict};
use theme::{ActiveTheme, Typeset, dp};

use super::{ReadingView, loading::Loading};
use crate::{age::age, view_callback, view_callback_with, written::Written};

pub(super) struct Entry {
    remark: Remark,
    pub written: Written,
    turned: BTreeSet<Part>,
    /// A bot's is one line until it's opened.
    folded: bool,
    /// How many unresolved threads its author is in, for someone's last review.
    line_comments: usize,
}

/// `issues` is what the address of a number such as `#12` starts with.
pub(super) fn entries(full: &FullPullRequest, issues: &str) -> Vec<Entry> {
    let is_last_review = |at: usize| {
        let after = &full.remarks[at + 1..];
        let of = &full.remarks[at];
        of.verdict.is_some()
            && !(after.iter()).any(|it| it.verdict.is_some() && it.author == of.author)
    };
    let entry = |(at, remark): (usize, &Remark)| Entry {
        written: Written::new(Document::comment_in(&remark.text, issues)),
        turned: BTreeSet::new(),
        folded: remark.by_bot && !remark.text.trim().is_empty(),
        line_comments: match is_last_review(at) {
            true => threads_with(&remark.author, &full.threads),
            false => 0,
        },
        remark: remark.clone(),
    };
    full.remarks.iter().enumerate().map(entry).collect()
}

fn threads_with(person: &str, threads: &[ReviewThread]) -> usize {
    let is_in = |thread: &&ReviewThread| {
        let mut comments = thread.comments.iter();
        !thread.resolved && comments.any(|comment| comment.author == person)
    };
    threads.iter().filter(is_in).count()
}

pub(super) fn mark(verdict: Verdict) -> ReviewMark {
    match verdict {
        Verdict::Approved => ReviewMark::Approved,
        Verdict::ChangesRequested => ReviewMark::ChangesRequested,
        Verdict::Commented => ReviewMark::Commented,
        Verdict::Dismissed => ReviewMark::Dismissed,
    }
}

impl ReadingView {
    /// `entries` in a space `width` wide, with a way to the newest when they're `long`.
    pub(super) fn draw_conversation(
        &self,
        entries: &[Entry],
        long: bool,
        width: Pixels,
        cx: &Context<Self>,
    ) -> Div {
        let colors = &cx.theme().colors;
        let density = cx.density();
        let newest = long.then(|| {
            Button::new("newest-remark", "Newest")
                .icon(IconName::ArrowDown)
                .style(ButtonStyle::Quiet)
                .small()
                .on_click(view_callback(cx, |this: &mut Self, window, cx| {
                    this.go_to_newest(window, cx);
                }))
        });
        let title = div()
            .flex()
            .items_center()
            .gap_2()
            // As tall without the button.
            .h(density.row_height)
            .child(
                div()
                    .typeset(density.title)
                    .text_color(colors.text_strong)
                    .child("Conversation"),
            )
            .child(
                div()
                    .flex_1()
                    .text_color(colors.text_muted)
                    .child(entries.len().to_string()),
            )
            .children(newest);
        let cards = entries.iter().enumerate();
        let cards = cards.map(|(at, entry)| self.remark_card(at, entry, width, cx));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .pt(dp(6.))
            .child(title)
            .children(cards)
    }

    fn remark_card(
        &self,
        at: usize,
        entry: &Entry,
        width: Pixels,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Entry {
            remark,
            written,
            turned,
            folded,
            line_comments,
        } = entry;
        let age = age(self.projects.read(cx).now(), remark.at);
        let age = match age.is_empty() {
            // The forge's clock can be ahead of this one.
            true => "now".into(),
            false => age,
        };
        let said = Said::new(remark.author.clone(), written.document.clone())
            .look(written.look.clone())
            .turned(turned.clone());
        RemarkCard::new(("remark", at), said, age, width)
            .review(remark.verdict.map(mark))
            .folded(*folded)
            .when(remark.by_bot, |card| {
                card.on_click(view_callback(cx, move |this: &mut Self, _, cx| {
                    this.change_remark(at, |entry| entry.folded = !entry.folded, cx)
                }))
            })
            .on_turn(view_callback_with(
                cx,
                move |this: &mut Self, part, _, cx| {
                    let turn = |entry: &mut Entry| {
                        if !entry.turned.remove(&part) {
                            entry.turned.insert(part);
                        }
                    };
                    this.change_remark(at, turn, cx)
                },
            ))
            .when(*line_comments > 0, |card| {
                card.under(self.line_comments(at, &remark.author, *line_comments, cx))
            })
            .into_any_element()
    }

    /// Lists the threads `person` is in.
    fn line_comments(&self, at: usize, person: &str, count: usize, cx: &Context<Self>) -> Button {
        let label = match count {
            1 => "1 line comment".into(),
            count => format!("{count} line comments"),
        };
        let person = person.to_string();
        Button::new(("line-comments", at), label)
            .icon(IconName::MessageSquare)
            .style(ButtonStyle::Quiet)
            .small()
            // They come with the files.
            .disabled(!matches!(self.loading, Loading::Done { .. }))
            .on_click(view_callback(cx, move |this: &mut Self, window, cx| {
                this.open_comments_by(person.clone(), cx);
                window.focus(&this.focus_handle, cx);
            }))
    }

    fn change_remark(
        &mut self,
        at: usize,
        change: impl FnOnce(&mut Entry),
        cx: &mut Context<Self>,
    ) {
        if let Some(overview) = &mut self.overview {
            if let Some(entry) = overview.conversation.get_mut(at) {
                change(entry);
            }
            overview.measure_again();
        }
        cx.notify();
    }
}
