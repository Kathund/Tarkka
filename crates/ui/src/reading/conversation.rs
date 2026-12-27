//! What was said about a pull request as a whole, oldest first, at the end of its overview.

use components::{Button, ButtonStyle, IconName, Thread, ThreadCard, height_at};
use gpui::{AnyElement, Context, Div, Pixels, Window, div, prelude::*};
use markdown::Document;
use model::{FullPullRequest, Remark, ReviewThread};
use theme::{ActiveTheme, Typeset, dp};

use super::{
    ReadingView, geometry::Geometry, loading::Loading, measure::Measured, thread_state::ThreadState,
};
use crate::{
    age::age_or_now, review_mark::mark, view_callback, view_callback_with, written::Written,
};

pub(super) struct Conversation {
    /// Oldest first.
    pub entries: Vec<Entry>,
    /// Where each is on the page, the space above it included.
    places: Geometry,
}

pub(super) struct Entry {
    remark: Remark,
    pub written: Written,
    /// A bot's is one line until it's opened.
    state: ThreadState,
    /// How many unresolved threads its author is in, for someone's last review.
    line_comments: usize,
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
        let heights = self.entries.iter().map(|entry| entry.state.height());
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
        state: ThreadState::new(!remark.by_bot || remark.text.trim().is_empty()),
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
        let changed = entries.filter(|(_, entry)| !entry.state.is_measured(measured));
        let cards = changed.map(|(at, entry)| (at, self.remark_card(at, entry, width, cx)));
        let cards: Vec<_> = cards.collect();
        let any = !cards.is_empty();
        for (at, card) in cards {
            let height = height_at(width, card, window, cx);
            if let Some(overview) = &mut self.overview {
                let entry = &mut overview.conversation.entries[at];
                entry.state.measure(measured, height);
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
            state,
            line_comments,
        } = entry;
        let said = (state.said(0, remark.author.clone(), written))
            .age(age_or_now(self.projects.read(cx).now(), remark.at));
        let thread = Thread::new(("remark", at), [said], width)
            .open(state.is_open())
            .when_some(remark.verdict.map(mark), |thread, mark| {
                thread.mark(mark.icon(&cx.theme().colors), mark.deed())
            })
            .on_turn(view_callback_with(
                cx,
                move |this: &mut Self, part, _, cx| {
                    this.change_remark(at, |state| state.turn(part), cx)
                },
            ))
            .when(*line_comments > 0, |thread| {
                thread.under(self.line_comments(at, &remark.author, *line_comments, cx))
            });
        let card = ThreadCard::new(thread).when(remark.by_bot, |card| {
            card.on_click(view_callback(cx, move |this: &mut Self, _, cx| {
                this.change_remark(at, ThreadState::toggle, cx)
            }))
        });
        let card = div().debug_selector(|| "remark".into()).child(card);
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
        change: impl FnOnce(&mut ThreadState),
        cx: &mut Context<Self>,
    ) {
        let overview = self.overview.as_mut();
        if let Some(entry) = overview.and_then(|it| it.conversation.entries.get_mut(at)) {
            change(&mut entry.state);
        }
        cx.notify();
    }
}
