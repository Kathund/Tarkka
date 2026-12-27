use gpui::{div, prelude::*};
use theme::{Dp, dp};

use super::{ProblemCard, Way};
use crate::{Button, ButtonStyle, IconName};

fn within(width: Dp, card: ProblemCard) -> gpui::AnyElement {
    div().w(width).child(card).into_any_element()
}

fn run() -> Button {
    Button::new("run", "Run in terminal")
        .icon(IconName::SquareTerminal)
        .style(ButtonStyle::Outline)
}

fn sign_in(id: &'static str) -> ProblemCard {
    let app = Way::new(
        IconName::GitPullRequest,
        "GitHub app",
        "Opens your browser.",
    )
    .button(Button::new("app", "Coming soon").disabled(true));
    let cli = Way::new(
        IconName::SquareTerminal,
        "GitHub CLI",
        "Installed, signed out",
    )
    .command("gh auth login")
    .button(run());
    ProblemCard::new(id, "Sign in to GitHub")
        .detail("Tarkka reads pull requests with your GitHub sign-in.")
        .way(app)
        .way(cli)
        .note("Or set GH_TOKEN and reopen Tarkka.")
}

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("problem_card", "gallery", || {
            let busy = Way::new(IconName::SquareTerminal, "GitHub CLI", "Signing in, in a terminal")
                .busy()
                .button(Button::new("show", "Show terminal").style(ButtonStyle::Outline));
            crate::Gallery::new("ProblemCard")
                .section(
                    "States",
                    [
                        ("Ways to solve it", within(dp(640.), sign_in("ways"))),
                        (
                            "One at work",
                            within(dp(560.), ProblemCard::new("busy", "Sign in to GitHub").way(busy)),
                        ),
                        (
                            "Trying again",
                            within(
                                dp(560.),
                                ProblemCard::new("retry", "Can't reach GitHub")
                                    .detail("Check your internet connection.")
                                    .on_retry(|_, _| {}),
                            ),
                        ),
                        (
                            "An error",
                            within(
                                dp(560.),
                                ProblemCard::new("error", "Couldn't read pull requests")
                                    .error("`gh` is too old to share its sign-in, so update it to 2.17 or newer")
                                    .on_retry(|_, _| {}),
                            ),
                        ),
                    ],
                )
                .section(
                    "Little room",
                    [
                        ("280", within(dp(280.), sign_in("narrow"))),
                        ("90, narrow", within(dp(90.), sign_in("narrowest").narrow(true))),
                    ],
                )
                .into_any_element()
        })
        .size(1300., 1360.),
    ]
}
