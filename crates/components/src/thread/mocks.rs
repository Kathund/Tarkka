use std::rc::Rc;

use gpui::{AnyElement, App, Pixels, Window, div, prelude::*};
use markdown::Document;
use theme::{ActiveTheme, Dp, dp};

use super::{ResolvedRow, Thread, ThreadCard, ThreadFold, ThreadRow};
use crate::{Button, ButtonStyle, DiffRow, Gallery, LineKind, ReviewMark, Said, ScrollBox};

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

fn rows(width: Pixels, cx: &App) -> [AnyElement; 5] {
    let row = |id, place, said| ThreadRow::new(id, place, said, width);
    let code = DiffRow::new(
        LineKind::Added,
        Some(88),
        "day.sort_by_key(|it| it.leaves);",
    );
    let code = div().font_family(cx.theme().fonts.code.clone()).child(code);
    let go = Button::new("go", "Go to line").style(ButtonStyle::Quiet);
    [
        row("shut", "hold.rs:10", aged(&TALK)).into_any_element(),
        row("opened", "timetable.rs:88", aged(&TALK))
            .open(true)
            .code(ScrollBox::new("code", code))
            .end(go.small())
            .into_any_element(),
        row("long", "hold_event.rs", aged(&TALK[..1])).into_any_element(),
        ResolvedRow::new("resolved", 1, true, |_, _| {}).into_any_element(),
        row("done", "keeper.rs, old code", aged(&TALK[1..]))
            .resolved(true)
            .into_any_element(),
    ]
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
                            "A review over its comments on the code",
                            sample(
                                "asked",
                                aged(&[("jonas", "The timing is right.")]),
                                |thread, cx| {
                                    let rows = rows(thread.width, cx);
                                    let thread = thread.open(true);
                                    let thread = reviewed(thread, ReviewMark::ChangesRequested, cx);
                                    ThreadCard::new(thread).rows(rows).into_any_element()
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
                .section(
                    "Behind a line",
                    [
                        (
                            "Folded",
                            sample("folded", aged(&TALK), |mut thread, _| {
                                let last = thread.said.pop();
                                ThreadFold::new("folded", "3 other comments", last, |_, _| {})
                                    .into_any_element()
                            }),
                        ),
                        (
                            "Opened",
                            sample("unfolded", Vec::new(), |_, _| {
                                ThreadFold::new("unfolded", "3 other comments", None, |_, _| {})
                                    .into_any_element()
                            }),
                        ),
                    ],
                )
                .into_any_element()
        })
        .size(860., 1600.),
    ]
}
