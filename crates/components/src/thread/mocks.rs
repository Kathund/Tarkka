use std::rc::Rc;

use gpui::{AnyElement, App, Window, div, prelude::*};
use markdown::Document;
use theme::{ActiveTheme, Dp, dp};

use super::{Thread, ThreadCard};
use crate::{Button, ButtonStyle, Gallery, IconName, ReviewMark, Said};

/// Comments by the people named, as they wrote them.
pub(crate) fn said(comments: &[(&'static str, &str)]) -> Vec<Said> {
    let said = comments
        .iter()
        .map(|&(author, text)| Said::new(author, Rc::new(Document::comment(text))));
    said.collect()
}

fn aged(comments: &[(&'static str, &str)]) -> Vec<Said> {
    let said = said(comments).into_iter().zip(["2h", "1h", "4m"]);
    said.map(|(said, age)| said.age(age)).collect()
}

#[derive(IntoElement)]
struct Sample {
    id: &'static str,
    said: Vec<Said>,
    width: Dp,
    with: fn(Thread, &App) -> AnyElement,
}

impl RenderOnce for Sample {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = self.width.to_pixels(window.rem_size());
        let thread = Thread::new(self.id, self.said, width);
        div().w(self.width).child((self.with)(thread, cx))
    }
}

fn sample(id: &'static str, said: Vec<Said>, with: fn(Thread, &App) -> AnyElement) -> AnyElement {
    let width = dp(760.);
    let sample = Sample {
        id,
        said,
        width,
        with,
    };
    sample.into_any_element()
}

fn card(thread: Thread, _: &App) -> AnyElement {
    ThreadCard::new(thread).into_any_element()
}

fn reviewed(thread: Thread, mark: ReviewMark, cx: &App) -> Thread {
    thread.mark(mark.icon(&cx.theme().colors), mark.deed())
}

const TALK: [(&str, &str); 3] = [
    (
        "mira",
        "Tried it with last Tuesday's timetable and the 09:12 held the right boat. Does the harbor office get told as well?",
    ),
    ("jonas", "Not yet, that's the next one."),
    ("mira", "Good, then this is fine."),
];
const COVERAGE: [(&str, &str); 1] = [(
    "coverage-bot",
    "Coverage went from 81.2% to 82.0%, with 4 files changed.\n\n| File | Before | After |\n|---|--:|--:|\n| `holds.rs` | 78% | 91% |",
)];

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("thread", "gallery", || {
            Gallery::new("Thread")
                .section(
                    "On its own",
                    [
                        (
                            "Closed",
                            sample("closed", aged(&TALK), |thread, _| thread.into_any_element()),
                        ),
                        (
                            "Open",
                            sample("open", aged(&TALK), |thread, _| {
                                thread.open(true).into_any_element()
                            }),
                        ),
                    ],
                )
                .section(
                    "In an outline",
                    [
                        ("Closed", sample("bot", aged(&COVERAGE), card)),
                        (
                            "Open",
                            sample("bot-open", aged(&COVERAGE), |thread, cx| {
                                card(thread.open(true), cx)
                            }),
                        ),
                        (
                            "A review, with a button under it",
                            sample(
                                "asked",
                                aged(&[("jonas", "The timing is right.")]),
                                |thread, cx| {
                                    let comments = Button::new("comments", "5 line comments")
                                        .icon(IconName::MessageSquare)
                                        .style(ButtonStyle::Quiet)
                                        .small();
                                    let thread = thread.open(true).under(comments);
                                    card(reviewed(thread, ReviewMark::ChangesRequested, cx), cx)
                                },
                            ),
                        ),
                        (
                            "A review without a word",
                            sample("approved", aged(&[("kaito", "")]), |thread, cx| {
                                card(reviewed(thread.open(true), ReviewMark::Approved, cx), cx)
                            }),
                        ),
                        (
                            "In 260",
                            Sample {
                                id: "narrow",
                                said: aged(&[("ragna-of-the-harbor-office", "Reads well.")]),
                                width: dp(260.),
                                with: |thread, cx| {
                                    let thread = thread.open(true);
                                    card(reviewed(thread, ReviewMark::Commented, cx), cx)
                                },
                            }
                            .into_any_element(),
                        ),
                    ],
                )
                .into_any_element()
        })
        .size(860., 1040.),
    ]
}
