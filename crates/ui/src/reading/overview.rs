//! The top of a pull request's page: what it's called, where it merges and what its author says
//! about it. The files follow it in the same scroll.

use std::{collections::BTreeSet, rc::Rc};

use components::{Avatar, DiffStat, FadeText, Icon, IconName, MarkdownText, height_at};
use gpui::{Context, Div, IntoElement, Pixels, SharedString, Task, Window, div, prelude::*};
use markdown::Document;
use model::{FullPullRequest, PullRequest};
use theme::{ActiveTheme, Dp, IconSize, Typeset, dp};

use super::{ReadingView, measure::Measured, status::Status};
use crate::{age::age, view_callback_with, written::Written};

/// How wide its text gets, as a comment does.
const WIDEST: Dp = dp(760.);
const PADDING_X: Dp = dp(24.);

pub(super) struct Overview {
    pub pull: PullRequest,
    pub status: Status,
    description: Written,
    /// The sections of the description that were opened or closed.
    turned: BTreeSet<usize>,
    /// How tall it is, and what that was measured from. `None` once something in it has changed.
    height: Option<(Measured, SharedString, Pixels)>,
    /// Whether it's what is being read, rather than a file.
    pub being_read: bool,
    /// Colors the description's code.
    _coloring: Task<()>,
}

impl Overview {
    pub fn new(full: &FullPullRequest, cx: &mut Context<ReadingView>) -> Self {
        let description = Written::new(Document::comment(&full.description));
        let coloring = description.coloring(None).map(|color| {
            let look = cx.background_spawn(async move { color() });
            cx.spawn(async move |view, cx| {
                let look = look.await;
                view.update(cx, |view: &mut ReadingView, cx| {
                    if let Some(overview) = &mut view.overview {
                        overview.description.look = look.into();
                        cx.notify();
                    }
                })
                .ok();
            })
        });
        Self {
            pull: full.pull.clone(),
            status: Status::new(full),
            description,
            turned: BTreeSet::new(),
            height: None,
            being_read: true,
            _coloring: coloring.unwrap_or_else(|| Task::ready(())),
        }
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
        let (_, _, height) = self.overview.as_ref()?.height.as_ref()?;
        Some(*height)
    }

    /// Only drawing it tells how tall it is. Only for while the page draws.
    pub(super) fn measure_overview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(measured) = self.measurements(window, cx) else {
            return;
        };
        let Some(overview) = &self.overview else {
            return;
        };
        let updated = self.updated(&overview.pull, cx);
        let known = overview.height.as_ref();
        if known.is_some_and(|(from, said, _)| *from == measured && *said == updated) {
            return;
        }
        let drawn = self.draw_overview(overview, measured.width, window, cx);
        let height = height_at(measured.width, drawn, window, cx);
        if let Some(overview) = &mut self.overview {
            overview.height = Some((measured, updated, height));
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
        let rem = window.rem_size();
        let inside = width - (PADDING_X * 2.).to_pixels(rem);
        let inside = inside.min(WIDEST.to_pixels(rem));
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
            .pb(dp(28.))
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
                    .child(description),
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
}
