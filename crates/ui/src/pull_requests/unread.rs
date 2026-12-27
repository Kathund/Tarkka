//! What the page says while there's no list to show: that it's being read, or why it can't be and
//! what to do about it.

use std::time::SystemTime;

use components::{Button, ButtonStyle, CommandBox, Icon, IconName, PanelMessage};
use gpui::{Context, Div, SharedString, div, prelude::*};
use model::{Desktop, ForgeCli, ForgeProblem, PullRequestList, Terminals, TokenSource, Unread};
use theme::{ActiveTheme, IconSize};

use super::page::Page;
use crate::view_callback;

const ID: &str = "pull-requests-unread";
const SIGN_IN: &str = "gh auth login";

impl Page {
    pub(super) fn nothing_read(&self, cx: &Context<Self>) -> Div {
        let list = self.finder.read(cx).list().read(cx);
        let message = match list.unread() {
            None => PanelMessage::loading("reading-pull-requests", "Reading pull requests"),
            Some(unread) => self.explained(unread, list, cx),
        };
        div().flex_1().min_h_0().child(message)
    }

    fn explained(
        &self,
        unread: &Unread,
        list: &PullRequestList,
        cx: &Context<Self>,
    ) -> PanelMessage {
        let title = match unread {
            Unread::Problem(ForgeProblem::NoToken { .. }) => "Sign in to GitHub".into(),
            _ => title(unread, list),
        };
        let icon = |name, color| Icon::new(name).size(IconSize::Large).color(color);
        let colors = &cx.theme().colors;
        let message = match unread {
            Unread::Failed(why) => PanelMessage::failed(ID, title, why.clone()),
            Unread::NotOnForge => {
                let icon = icon(IconName::GitPullRequest, colors.text_muted);
                PanelMessage::explained(ID, icon, title, where_it_is(list))
            }
            Unread::Problem(problem) => {
                let icon = match problem {
                    ForgeProblem::NoToken { .. } => icon(IconName::User, colors.text_muted),
                    ForgeProblem::RateLimited { .. } => icon(IconName::Clock, colors.diff_modified),
                    _ => icon(IconName::CircleX, colors.diff_removed),
                };
                let message =
                    PanelMessage::explained(ID, icon, title, self.what_to_do(problem, cx));
                self.with_command(message, problem, cx)
            }
        };
        match can_try_again(unread) {
            true => message.on_retry(view_callback(cx, |page: &mut Self, _, cx| page.read(cx))),
            false => message,
        }
    }

    fn what_to_do(&self, problem: &ForgeProblem, cx: &Context<Self>) -> String {
        match problem {
            ForgeProblem::NoToken { cli } => {
                let how = match cli {
                    ForgeCli::Installed => ". Run this to sign in",
                    ForgeCli::Missing { .. } => ", and it isn't installed. Install it first",
                };
                format!(
                    "Tarkka uses the GitHub CLI's sign-in{how}, or set GH_TOKEN and reopen Tarkka."
                )
            }
            ForgeProblem::Refused { token } => match token {
                TokenSource::Variable(name) => format!(
                    "The token in {name} has expired or was revoked. Set a new one and reopen \
                     Tarkka."
                ),
                TokenSource::Cli => "The GitHub CLI's sign-in expired or was revoked. Run \
                                     this to sign in again."
                    .into(),
            },
            ForgeProblem::Hidden { me, token } => {
                let (through, again) = match token {
                    TokenSource::Variable(name) => (*name, ""),
                    TokenSource::Cli => (
                        "the GitHub CLI",
                        " Signing in again covers that and another account.",
                    ),
                };
                format!(
                    "You're signed in as {me} through {through}. Either the repository moved, or \
                     {me} has no access to it. If its organization uses single sign-on, the token \
                     has to be authorized there.{again}"
                )
            }
            ForgeProblem::RateLimited { until, me } => {
                let shared = (me.as_ref())
                    .map(|me| format!("Everything signed in as {me} shares it. "))
                    .unwrap_or_default();
                let at = Desktop::global(cx).clock(*until);
                let left = minutes_left(self.now(cx), *until);
                format!("{shared}Tarkka reads the list at {at}, in {left}.")
            }
            ForgeProblem::Offline => "Check your internet connection, then try again.".into(),
        }
    }

    /// Adds the command that solves `problem`, and a button that runs it where there are terminals.
    fn with_command(
        &self,
        message: PanelMessage,
        problem: &ForgeProblem,
        cx: &Context<Self>,
    ) -> PanelMessage {
        let button = |id, label, icon| {
            Button::new(id, label)
                .icon(icon)
                .style(ButtonStyle::Outline)
                .small()
        };
        let command = match problem {
            ForgeProblem::NoToken {
                cli: ForgeCli::Missing { install },
            } => match install {
                Some(install) => *install,
                None => {
                    let open = button("get-gh", "Open cli.github.com", IconName::Globe);
                    return message
                        .action(open.on_click(|_, cx| cx.open_url("https://cli.github.com")));
                }
            },
            ForgeProblem::NoToken { .. }
            | ForgeProblem::Refused {
                token: TokenSource::Cli,
            }
            | ForgeProblem::Hidden {
                token: TokenSource::Cli,
                ..
            } => SIGN_IN,
            _ => return message,
        };
        let message = message.action(CommandBox::new("command", command));
        let terminals = Terminals::try_global(cx);
        if !terminals.is_some_and(|terminals| terminals.read(cx).available()) {
            return message;
        }
        let run = self.run.clone();
        let button = button(
            "run-in-terminal",
            "Run in terminal",
            IconName::SquareTerminal,
        );
        message.action(button.on_click(move |window, cx| run(command.into(), window, cx)))
    }
}

/// Such as "Can't reach GitHub", which what that leaves can follow.
pub(super) fn title(unread: &Unread, list: &PullRequestList) -> SharedString {
    let problem = match unread {
        Unread::NotOnForge => return "This project isn't on GitHub".into(),
        Unread::Failed(_) => return "Couldn't read pull requests".into(),
        Unread::Problem(problem) => problem,
    };
    match problem {
        ForgeProblem::NoToken { .. } => "You're signed out of GitHub".into(),
        ForgeProblem::Refused { .. } => "GitHub didn't accept your sign-in".into(),
        ForgeProblem::Hidden { .. } => {
            let path = (list.repository()).map_or("this repository", |found| &found.path);
            format!("GitHub won't show {path}").into()
        }
        ForgeProblem::RateLimited { me: Some(_), .. } => "GitHub's hourly limit is used up".into(),
        // This can be the limit on how fast they come, which isn't hourly.
        ForgeProblem::RateLimited { me: None, .. } => "Too many requests to GitHub".into(),
        ForgeProblem::Offline => "Can't reach GitHub".into(),
    }
}

/// Whether reading again right now can go another way. After signing in, coming back to the page
/// reads the list, and a variable is only read when Tarkka starts.
fn can_try_again(unread: &Unread) -> bool {
    match unread {
        Unread::NotOnForge => false,
        Unread::Failed(_) => true,
        Unread::Problem(problem) => {
            matches!(problem, ForgeProblem::Hidden { .. } | ForgeProblem::Offline)
        }
    }
}

fn where_it_is(list: &PullRequestList) -> String {
    let at = match &list.hosts()[..] {
        [] if list.is_local() => "It has no remotes".into(),
        [] => "Its remote is a folder".into(),
        [host] => format!("Its remote is on {host}"),
        [hosts @ .., last] => format!("Its remotes are on {} and {last}", hosts.join(", ")),
    };
    format!("{at}. Tarkka reads pull requests from github.com.")
}

/// Counts the minute that has begun, and at least one.
fn minutes_left(now: SystemTime, until: SystemTime) -> String {
    let left = until.duration_since(now).unwrap_or_default();
    match left.as_secs_f32() / 60. {
        minutes if minutes <= 1. => "1 minute".into(),
        minutes => format!("{} minutes", minutes.ceil()),
    }
}
