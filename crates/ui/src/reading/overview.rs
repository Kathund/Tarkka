//! The top of a pull request's page: what it's called, where it merges and what was said about it.
//! The files follow it in the same scroll.

use std::{collections::BTreeSet, iter, rc::Rc};

use components::{Avatar, DiffStat, FadeText, Icon, IconName, MarkdownText, height_at};
use gpui::{Context, Div, IntoElement, Pixels, SharedString, Task, Window, div, prelude::*};
use markdown::Document;
use model::{FullPullRequest, PullRequest};
use theme::{ActiveTheme, Dp, IconSize, Typeset, WindowTheme, dp};

use super::{
    ReadingView,
    conversation::{self, Entry},
    measure::Measured,
    status::Status,
    step_bar,
};
use crate::{age::age, view_callback_with, written::Written};

/// How wide its text gets, as a comment does.
const WIDEST: Dp = dp(760.);
const PADDING_X: Dp = dp(24.);
const PADDING_BOTTOM: Dp = dp(28.);

pub(super) struct Overview {
    pub pull: PullRequest,
    pub status: Status,
    description: Written,
    /// The sections of the description that were opened or closed.
    turned: BTreeSet<usize>,
    /// Oldest first.
    pub conversation: Vec<Entry>,
    /// `None` once something in it has changed.
    height: Option<Height>,
    /// Whether it's what is being read, rather than a file.
    pub being_read: bool,
    /// Colors the code in what was said.
    _coloring: Task<()>,
}

struct Height {
    /// What it was measured from.
    from: (Measured, SharedString),
    whole: Pixels,
    conversation: Pixels,
}

impl Overview {
    /// `issues` is what the address of a number such as `#12` starts with.
    pub fn new(full: &FullPullRequest, issues: &str, cx: &mut Context<ReadingView>) -> Self {
        let mut overview = Self {
            pull: full.pull.clone(),
            status: Status::new(full),
            description: Written::new(Document::comment_in(&full.description, issues)),
            turned: BTreeSet::new(),
            conversation: conversation::entries(full, issues),
            height: None,
            being_read: true,
            _coloring: Task::ready(()),
        };
        overview._coloring = overview.color(cx);
        overview
    }

    fn written(&mut self) -> impl Iterator<Item = &mut Written> {
        let said = self.conversation.iter_mut().map(|entry| &mut entry.written);
        iter::once(&mut self.description).chain(said)
    }

    fn color(&mut self, cx: &mut Context<ReadingView>) -> Task<()> {
        let written = self.written().enumerate();
        let colorings = written.filter_map(|(at, written)| Some((at, written.coloring(None)?)));
        let colorings: Vec<_> = colorings.collect();
        if colorings.is_empty() {
            return Task::ready(());
        }
        let looks = cx.background_spawn(async move {
            let looks = colorings.into_iter().map(|(at, color)| (at, color()));
            looks.collect::<Vec<_>>()
        });
        cx.spawn(async move |view, cx| {
            let looks = looks.await;
            view.update(cx, |view: &mut ReadingView, cx| {
                for (at, look) in looks {
                    let overview = view.overview.as_mut();
                    if let Some(written) = overview.and_then(|it| it.written().nth(at)) {
                        written.look = look.into();
                    }
                }
                cx.notify();
            })
            .ok();
        })
    }

    /// Call it when something in it changed.
    pub fn measure_again(&mut self) {
        self.height = None;
    }
}

impl ReadingView {
    pub(super) fn reads_overview(&self) -> bool {
        (self.overview.as_ref()).is_some_and(|overview| overview.being_read)
    }

    /// `None` when it has none.
    pub(super) fn overview_height(&self) -> Option<Pixels> {
        Some(self.overview.as_ref()?.height.as_ref()?.whole)
    }

    /// Only drawing it tells how tall it is. Only for while the page draws.
    pub(super) fn measure_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(measured) = self.measurements(window, cx) else {
            return;
        };
        let Some(overview) = &self.overview else {
            return;
        };
        let from = (measured, self.updated(&overview.pull, cx));
        if (overview.height.as_ref()).is_some_and(|height| height.from == from) {
            return;
        }
        let inside = width_inside(measured.width, window);
        let conversation = self.draw_conversation(&overview.conversation, false, inside, cx);
        let drawn = self.draw_overview(overview, measured.width, window, cx);
        let height = Height {
            from,
            whole: height_at(measured.width, drawn, window, cx),
            conversation: height_at(inside, conversation, window, cx),
        };
        if let Some(overview) = &mut self.overview {
            overview.height = Some(height);
        }
        self.measured = None;
    }

    fn updated(&self, pull: &PullRequest, cx: &Context<Self>) -> SharedString {
        let age = age(self.projects.read(cx).now(), pull.updated);
        match age.is_empty() {
            // The forge's clock can be ahead of this one.
            true => "updated just now".into(),
            false => format!("updated {age} ago").into(),
        }
    }

    fn turn_section(&mut self, section: usize, cx: &mut Context<Self>) {
        if let Some(overview) = &mut self.overview {
            if !overview.turned.remove(&section) {
                overview.turned.insert(section);
            }
            overview.measure_again();
        }
        cx.notify();
    }

    /// `overview` on a page `width` wide.
    pub(super) fn draw_overview(
        &self,
        overview: &Overview,
        width: Pixels,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let density = cx.density();
        let inside = width_inside(width, window);
        let conversation = (!overview.conversation.is_empty()).then(|| {
            // When its start and its end don't fit on the page together.
            let page = self.bounds.get().map(|page| page.size.height);
            let height = overview.height.as_ref().map(|height| height.conversation);
            let long = height > page;
            self.draw_conversation(&overview.conversation, long, inside, cx)
        });
        let description = match overview.description.document.blocks.is_empty() {
            true => div()
                .text_color(theme.colors.text_faint)
                .child("No description")
                .into_any_element(),
            false => {
                MarkdownText::new("description", overview.description.document.clone(), inside)
                    .look(overview.description.look.clone())
                    .turned(overview.turned.iter().copied())
                    .on_section(Rc::new(view_callback_with(
                        cx,
                        |this: &mut Self, section, _, cx| this.turn_section(section, cx),
                    )))
                    .into_any_element()
            }
        };
        div()
            .w_full()
            .px(PADDING_X)
            .pt(dp(22.))
            .pb(PADDING_BOTTOM)
            .font_family(theme.fonts.ui.clone())
            .typeset(density.body)
            .text_color(theme.colors.text)
            .whitespace_normal()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w(inside)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .typeset(density.heading)
                                    .text_color(theme.colors.text_strong)
                                    .child(overview.pull.title.clone()),
                            )
                            .child(self.about(&overview.pull, cx)),
                    )
                    .child(self.draw_status(&overview.status, &overview.pull, cx))
                    .child(description)
                    .children(conversation),
            )
    }

    /// Who wrote it, where it merges, its size and age, and the way to its page.
    fn about(&self, pull: &PullRequest, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let colors = &theme.colors;
        let part = || div().flex().min_w_0().items_center().gap(dp(6.));
        let icon = |name| Icon::new(name).size(IconSize::Small);
        let branch = |name: &SharedString| {
            div()
                .min_w_0()
                .font_family(theme.fonts.code.clone())
                .child(FadeText::new(name.clone(), |colors| colors.surface_app))
        };
        let url = pull.url.clone();
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(dp(14.))
            .gap_y(dp(6.))
            .typeset(cx.density().small)
            .text_color(colors.text_muted)
            .child(
                part()
                    .child(Avatar::new(pull.author.clone()).small())
                    .child(pull.author.clone()),
            )
            .child(
                part()
                    .max_w_full()
                    .child(icon(IconName::GitBranch).color(colors.text_muted))
                    .child(branch(&pull.head))
                    .child("into")
                    // A long name for the other gives way to it.
                    .child(branch(&pull.base).flex_none().max_w_1_2()),
            )
            .child(DiffStat::new(pull.added, pull.removed))
            .child(self.updated(pull, cx))
            .child(
                part()
                    .id("open-on-forge")
                    .debug_selector(|| "open-on-forge".into())
                    .cursor_pointer()
                    .text_color(colors.accent_fg)
                    .hover(|link| link.underline())
                    .child(icon(IconName::Globe).color(colors.accent_fg))
                    .child("Open on GitHub")
                    .on_click(move |_, _, cx| cx.open_url(&url)),
            )
    }

    /// Goes back to the top of the page.
    pub(super) fn go_to_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_overview(cx);
        self.glide(Pixels::ZERO, window, cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }

    /// Goes to the end of the conversation, over what floats at the bottom of the page.
    pub(super) fn go_to_newest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((overview, page)) = self.overview_height().zip(self.bounds.get()) else {
            return;
        };
        let covered = step_bar::room(window.density(cx)) - PADDING_BOTTOM + dp(8.);
        let end = overview + covered.to_pixels(window.rem_size()) - page.size.height;
        self.glide(end.max(Pixels::ZERO), window, cx);
        window.focus(&self.focus_handle, cx);
        cx.notify();
    }
}

/// How wide what's in it is on a page `width` wide.
fn width_inside(width: Pixels, window: &Window) -> Pixels {
    let rem = window.rem_size();
    let inside = width - (PADDING_X * 2.).to_pixels(rem);
    inside.min(WIDEST.to_pixels(rem))
}
