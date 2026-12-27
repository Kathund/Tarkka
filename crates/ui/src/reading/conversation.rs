//! What was said about a pull request as a whole, oldest first, at the end of its overview.

use std::collections::BTreeSet;

use components::{Button, ButtonStyle, IconName, Part, RemarkCard, ReviewMark, Said, height_at};
use gpui::{AnyElement, Context, Div, Pixels, Window, div, prelude::*};
use markdown::Document;
use model::{FullPullRequest, Remark, ReviewThread, Verdict};
use theme::{ActiveTheme, Typeset, dp};

use super::{ReadingView, geometry::Geometry, loading::Loading, measure::Measured};
use crate::{age::age, view_callback, view_callback_with, written::Written};

pub(super) struct Conversation {
    /// Oldest first.
    pub entries: Vec<Entry>,
    /// Where each is on the page, the space above it included.
    places: Geometry,
}

pub(super) struct Entry {
    remark: Remark,
    pub written: Written,
    turned: BTreeSet<Part>,
    /// A bot's is one line until it's opened.
    folded: bool,
    /// How many unresolved threads its author is in, for someone's last review.
    line_comments: usize,
    /// How tall its card is, and what that was measured from. `None` once the card has changed.
    height: Option<(Measured, Pixels)>,
}

impl Conversation {
    /// `issues` is what the address of a number such as `#12` starts with.
    pub fn new(full: &FullPullRequest, issues: &str) -> Self {
        Self {
            entries: entries(full, issues),
            places: Geometry::default(),
        }
    }

    /// Puts the cards under each other, the first of them `above` down. Returns where they end.
    pub fn place(&mut self, above: Pixels) -> Pixels {
        let heights = self.entries.iter().map(|entry| entry.height);
        let heights = heights.map(|height| height.map_or(Pixels::ZERO, |(_, height)| height));
        self.places = Geometry::under(above, heights);
        self.places.height()
    }

    fn height(&self) -> Pixels {
        self.places.height() - self.places.top(0)
    }
}

fn entries(full: &FullPullRequest, issues: &str) -> Vec<Entry> {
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
        height: None,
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
    /// What goes over the cards, with a way to the newest when they don't fit on the page.
    pub(super) fn conversation_title(
        &self,
        conversation: &Conversation,
        cx: &Context<Self>,
    ) -> Div {
        let colors = &cx.theme().colors;
        let density = cx.density();
        let page = self.bounds.get().map(|page| page.size.height);
        let long = page.is_some_and(|page| conversation.height() > page);
        let newest = long.then(|| {
            Button::new("newest-remark", "Newest")
                .icon(IconName::ArrowDown)
                .style(ButtonStyle::Quiet)
                .small()
                .on_click(view_callback(cx, |this: &mut Self, window, cx| {
                    this.go_to_newest(window, cx);
                }))
        });
        div()
            .flex()
            .items_center()
            .gap_2()
            .mt(dp(6.))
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
                    .child(conversation.entries.len().to_string()),
            )
            .children(newest)
    }

    /// Only drawing a card tells how tall it is. Skips those that were measured as they are now.
    /// Returns whether any wasn't. Only for while the page draws.
    pub(super) fn measure_remarks(
        &mut self,
        measured: Measured,
        width: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(overview) = &self.overview else {
            return false;
        };
        let entries = overview.conversation.entries.iter().enumerate();
        let changed = entries.filter(|(_, entry)| {
            let known = entry.height;
            known.is_none_or(|(from, _)| from != measured)
        });
        let cards = changed.map(|(at, entry)| (at, self.remark_card(at, entry, width, cx)));
        let cards: Vec<_> = cards.collect();
        let any = !cards.is_empty();
        for (at, card) in cards {
            let height = height_at(width, card, window, cx);
            if let Some(overview) = &mut self.overview {
                overview.conversation.entries[at].height = Some((measured, height));
            }
        }
        any
    }

    /// The cards that show between `top` and `bottom`, each with where it goes.
    pub(super) fn remarks_between(
        &self,
        conversation: &Conversation,
        (top, bottom): (Pixels, Pixels),
        width: Pixels,
        cx: &Context<Self>,
    ) -> Vec<(Pixels, AnyElement)> {
        let Conversation { entries, places } = conversation;
        if entries.is_empty() || bottom < places.top(0) {
            return Vec::new();
        }
        let shown = places.row_at(top)..=places.row_at(bottom);
        let cards = shown.map(|at| {
            let card = self.remark_card(at, &entries[at], width, cx);
            (places.top(at), card)
        });
        cards.collect()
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
            height: _,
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
        let card = RemarkCard::new(("remark", at), said, age, width)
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
            });
        div().pt_2().child(card).into_any_element()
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
        let overview = self.overview.as_mut();
        if let Some(entry) = overview.and_then(|it| it.conversation.entries.get_mut(at)) {
            change(entry);
            entry.height = None;
        }
        cx.notify();
    }
}
