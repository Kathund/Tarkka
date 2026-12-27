//! The box on a pull request's overview that says how its checks went and who reviewed it.

use components::{
    Avatar, Button, ButtonStyle, FadeText, Icon, IconName, ReviewMark, Spinner, text_tooltip,
};
use gpui::{AnyElement, App, Context, Div, ElementId, SharedString, div, prelude::*};
use model::{Check, CheckState, Checks, FullPullRequest, PullRequest, Verdict};
use theme::{ActiveTheme, IconSize, Typeset, dp};

use super::ReadingView;
use crate::{
    age::{age, took},
    view_callback,
};

pub(super) struct Status {
    checks: Vec<Check>,
    waiting_on: Vec<SharedString>,
    /// Whether the checks are listed. A failed one lists them by itself.
    checks_open: bool,
    /// Whether the ones that passed are listed under the others.
    passed_open: bool,
}

impl Status {
    pub fn new(full: &FullPullRequest) -> Self {
        let mut status = Self {
            checks: full.checks.clone(),
            waiting_on: full.waiting_on.clone(),
            checks_open: false,
            passed_open: false,
        };
        status.checks_open = status.failed();
        status
    }

    pub fn failed(&self) -> bool {
        self.counts().failed > 0
    }

    /// Leaves out the skipped ones.
    fn counts(&self) -> Checks {
        self.checks.iter().collect()
    }

    /// The checks in `state`, each with its place among them all, since two can share a name.
    fn those(&self, state: CheckState) -> impl Iterator<Item = (usize, &Check)> {
        let checks = self.checks.iter().enumerate();
        checks.filter(move |(_, check)| check.state == state)
    }

    /// Who hasn't reviewed it yet, if anyone was asked. It can't tell which of them is the person
    /// looking, only that one is.
    fn waiting(&self, wants_you: bool) -> Option<String> {
        let others = self.waiting_on.len().saturating_sub(1);
        match (wants_you, others) {
            (true, 0) => Some("waiting for you".into()),
            (true, 1) => Some("waiting for you and 1 other".into()),
            (true, others) => Some(format!("waiting for you and {others} others")),
            (false, _) if self.waiting_on.is_empty() => None,
            (false, _) => Some(format!("waiting for {}", self.waiting_on.join(", "))),
        }
    }
}

/// How the checks went, taken together. `None` without any.
fn summary(counts: Checks) -> Option<String> {
    let all = counts.total();
    Some(match (counts.failed, counts.running) {
        (0, 0) if all == 0 => return None,
        (0, 0) if all == 1 => "1 check passed".into(),
        (0, 0) => format!("{all} checks passed"),
        (0, _) if all == 1 => "1 check running".into(),
        (0, running) => format!("{running} of {all} checks running"),
        (_, _) if all == 1 => "1 check failed".into(),
        (failed, _) => format!("{failed} of {all} checks failed"),
    })
}

fn mark(verdict: Verdict) -> ReviewMark {
    match verdict {
        Verdict::Approved => ReviewMark::Approved,
        Verdict::ChangesRequested => ReviewMark::ChangesRequested,
        Verdict::Commented => ReviewMark::Commented,
        Verdict::Dismissed => ReviewMark::Dismissed,
    }
}

fn icon(id: impl Into<ElementId>, state: CheckState, cx: &App) -> AnyElement {
    let colors = &cx.theme().colors;
    match state {
        CheckState::Running => Spinner::new(id)
            .size(IconSize::Medium)
            .color(colors.diff_modified)
            .into_any_element(),
        CheckState::Failed => failed_mark(cx).into_any_element(),
        CheckState::Passed | CheckState::Skipped => Icon::new(IconName::CircleCheck)
            .size(IconSize::Medium)
            .color(colors.diff_added)
            .into_any_element(),
    }
}

/// Marks what a failed check is about.
pub(super) fn failed_mark(cx: &App) -> Icon {
    Icon::new(IconName::CircleX)
        .size(IconSize::Medium)
        .color(cx.theme().colors.diff_removed)
}

/// The arrow of a row that lists more when it's clicked.
fn arrow(open: bool, cx: &App) -> Icon {
    Icon::new(match open {
        true => IconName::ChevronDown,
        false => IconName::ChevronRight,
    })
    .size(IconSize::Small)
    .color(cx.theme().colors.text_faint)
}

fn row() -> Div {
    div().flex().items_center().gap(dp(9.)).px_3().py(dp(9.))
}

impl ReadingView {
    pub(super) fn draw_status(
        &self,
        status: &Status,
        pull: &PullRequest,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = &cx.theme().colors;
        let mut rows = self.check_rows(status, cx);
        rows.push(reviewers(status, pull, cx).into_any_element());
        let rows = rows.into_iter().enumerate().map(|(index, row)| {
            div()
                .when(index > 0, |row| {
                    row.border_t_1().border_color(colors.border_subtle)
                })
                .child(row)
        });
        div()
            .rounded(cx.density().radius_lg)
            .border_1()
            .border_color(colors.border)
            .typeset(cx.density().body)
            .children(rows)
    }

    /// Lists the failed ones first, then the ones still running, and the rest only when asked to.
    fn check_rows(&self, status: &Status, cx: &Context<Self>) -> Vec<AnyElement> {
        let counts = status.counts();
        let Some(summary) = summary(counts) else {
            return Vec::new();
        };
        let colors = &cx.theme().colors;
        let state = match (counts.failed, counts.running) {
            (0, 0) => CheckState::Passed,
            (0, _) => CheckState::Running,
            _ => CheckState::Failed,
        };
        let head = row()
            .id("checks")
            .debug_selector(|| "checks".into())
            .cursor_pointer()
            .child(icon("checks-running", state, cx))
            .child(
                div()
                    .flex_1()
                    .when(status.failed(), |text| text.text_color(colors.text_strong))
                    .child(summary),
            )
            .child(arrow(status.checks_open, cx))
            .on_click(self.turns(cx, |status| status.checks_open = !status.checks_open));
        let mut rows = vec![head.into_any_element()];
        if !status.checks_open {
            return rows;
        }
        let first = [CheckState::Failed, CheckState::Running];
        let first = first.into_iter().flat_map(|state| status.those(state));
        rows.extend(first.map(|(place, check)| self.check_row(place, check, cx)));
        // With nothing else to list, there's nothing to fold them away from.
        let folds = rows.len() > 1 && counts.passed > 0;
        if folds {
            let passed = row()
                .id("passed")
                .debug_selector(|| "passed-checks".into())
                .cursor_pointer()
                .pl(dp(28.))
                .text_color(colors.text_muted)
                .child(arrow(status.passed_open, cx))
                .child(format!("{} passed", counts.passed))
                .on_click(self.turns(cx, |status| status.passed_open = !status.passed_open));
            rows.push(passed.into_any_element());
        }
        if !folds || status.passed_open {
            let passed = status.those(CheckState::Passed);
            rows.extend(passed.map(|(place, check)| self.check_row(place, check, cx)));
        }
        rows
    }

    /// Changes what the box lists, which makes the overview taller or shorter.
    fn turns(
        &self,
        cx: &Context<Self>,
        turn: impl Fn(&mut Status) + 'static,
    ) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut App) + 'static {
        let turn = view_callback(cx, move |this: &mut Self, _, cx| {
            if let Some(overview) = &mut this.overview {
                turn(&mut overview.status);
                overview.measure_again();
            }
            cx.notify();
        });
        move |_, window, cx| turn(window, cx)
    }

    fn check_row(&self, place: usize, check: &Check, cx: &Context<Self>) -> AnyElement {
        let colors = &cx.theme().colors;
        let now = self.projects.read(cx).now();
        let lasted = check.started.zip(check.ended);
        let lasted = lasted.and_then(|(started, ended)| ended.duration_since(started).ok());
        let word = match check.state {
            CheckState::Failed => "failed",
            _ => "passed",
        };
        let how = match (check.state, check.started, lasted) {
            // The forge's clock can be ahead of this one.
            (CheckState::Running, Some(started), _) if started > now => "just started".into(),
            (CheckState::Running, Some(started), _) => format!("running for {}", age(now, started)),
            (CheckState::Running, None, _) => "waiting to start".into(),
            (_, _, Some(lasted)) => format!("{word} after {}", took(lasted)),
            (_, _, None) => word.into(),
        };
        let log = check.log.clone();
        let log = log
            .filter(|_| check.state == CheckState::Failed)
            .map(|url| {
                Button::new(("check-log", place), "Open log")
                    .style(ButtonStyle::Quiet)
                    .small()
                    .on_click(move |_, cx| cx.open_url(&url))
            });
        let faded = |text: SharedString| FadeText::new(text, |colors| colors.surface_app);
        row()
            .pl(dp(28.))
            .child(icon(("check-running", place), check.state, cx))
            .child(
                div()
                    .min_w_0()
                    .text_color(colors.text_strong)
                    .child(faded(check.name.clone())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .typeset(cx.density().small)
                    .text_color(colors.text_muted)
                    .child(faded(how.into())),
            )
            .children(log)
            .into_any_element()
    }
}

/// What each reviewer said last, and who's still to say something.
fn reviewers(status: &Status, pull: &PullRequest, cx: &App) -> Div {
    let colors = &cx.theme().colors;
    let who = pull.reviews.iter().map(|review| {
        let mark = mark(review.verdict);
        div()
            .id(SharedString::from(format!("review-by-{}", review.by)))
            .flex()
            .items_center()
            .gap(dp(6.))
            .tooltip(text_tooltip(mark.name().into()))
            .child(Avatar::new(review.by.clone()).small())
            .child(review.by.clone())
            .child(mark.icon(colors))
    });
    let none = pull.reviews.is_empty().then(|| {
        div()
            .flex()
            .items_center()
            .gap(dp(9.))
            .text_color(colors.text_muted)
            .child(ReviewMark::Commented.icon(colors))
            .child("No reviews yet")
    });
    let waiting = status.waiting(pull.wants_you);
    row()
        .flex_wrap()
        .gap_x_4()
        .gap_y(dp(6.))
        .children(none)
        .children(who)
        .children(waiting.map(|waiting| div().text_color(colors.text_faint).child(waiting)))
}
