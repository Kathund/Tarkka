use gpui::{AnyElement, App, Window, div, prelude::*};
use theme::{Dp, dp};

use super::RemarkCard;
use crate::{Button, ButtonStyle, Gallery, IconName, ReviewMark, comment_card::said};

#[derive(IntoElement)]
struct Sample {
    id: &'static str,
    who: &'static str,
    text: &'static str,
    width: Dp,
    with: fn(RemarkCard) -> RemarkCard,
}

impl RenderOnce for Sample {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let width = self.width.to_pixels(window.rem_size());
        let said = said(&[(self.who, self.text)]).remove(0);
        let card = RemarkCard::new(self.id, said.age("2h"), width);
        div().w(self.width).child((self.with)(card))
    }
}

fn sample(
    id: &'static str,
    who: &'static str,
    text: &'static str,
    with: fn(RemarkCard) -> RemarkCard,
) -> AnyElement {
    let width = dp(760.);
    let sample = Sample {
        id,
        who,
        text,
        width,
        with,
    };
    sample.into_any_element()
}

const TOLD: &str = "Tried it with last Tuesday's timetable and the 09:12 held the right boat. Does the harbor office get told as well?";
const COVERAGE: &str = "Coverage went from 81.2% to 82.0%, with 4 files changed.\n\n| File | Before | After |\n|---|--:|--:|\n| `holds.rs` | 78% | 91% |";

fn with_comments(card: RemarkCard) -> RemarkCard {
    let comments = Button::new("line-comments", "5 line comments");
    card.under(
        comments
            .icon(IconName::MessageSquare)
            .style(ButtonStyle::Quiet)
            .small(),
    )
}

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("remark_card", "gallery", || {
            Gallery::new("RemarkCard")
                .section(
                    "A comment",
                    [
                        ("A person's", sample("person", "mira", TOLD, |card| card)),
                        (
                            "A bot's",
                            sample("bot", "coverage-bot", COVERAGE, |card| card.folded(true)),
                        ),
                        (
                            "A bot's, open",
                            sample("open", "coverage-bot", COVERAGE, |card| card),
                        ),
                    ],
                )
                .section(
                    "A review",
                    [
                        (
                            "With comments on lines",
                            sample("asked", "jonas", "The timing is right.", |card| {
                                with_comments(card.review(Some(ReviewMark::ChangesRequested)))
                            }),
                        ),
                        (
                            "Without a word",
                            sample("approved", "kaito", "", |card| {
                                card.review(Some(ReviewMark::Approved))
                            }),
                        ),
                        (
                            "In 260",
                            Sample {
                                id: "narrow",
                                who: "ragna-of-the-harbor-office",
                                text: "Reads well.",
                                width: dp(260.),
                                with: |card| card.review(Some(ReviewMark::Commented)),
                            }
                            .into_any_element(),
                        ),
                    ],
                )
                .into_any_element()
        })
        .size(860., 900.),
    ]
}
