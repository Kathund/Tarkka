//! Why the forge couldn't be read and each way to solve it, on a card.

use std::time::SystemTime;

use components::{Button, ButtonStyle, IconName, ProblemCard, Way};
use gpui::{App, SharedString};
use model::{Desktop, ForgeCli, ForgeProblem, ForgeRepository, Terminals, TokenSource};

use super::{Ask, SignIn, Step};

/// The step that solves `problem`, if a command can.
fn step(problem: &ForgeProblem) -> Option<Step> {
    match problem {
        ForgeProblem::NoToken {
            cli: ForgeCli::Missing { install },
        } => install.map(Step::Install),
        ForgeProblem::NoToken {
            cli: ForgeCli::Installed,
        }
        | ForgeProblem::Refused {
            token: TokenSource::Cli,
        }
        | ForgeProblem::Hidden {
            token: TokenSource::Cli,
            ..
        } => Some(Step::SignIn),
        _ => None,
    }
}

/// Such as "Can't reach GitHub", which what that leaves can follow.
pub(crate) fn title(problem: &ForgeProblem, repository: Option<&ForgeRepository>) -> SharedString {
    match problem {
        ForgeProblem::NoToken { .. } => "You're signed out of GitHub".into(),
        ForgeProblem::Refused { token } => match token {
            TokenSource::Variable(name) => format!("GitHub didn't accept {name}").into(),
            TokenSource::Cli => "GitHub didn't accept your sign-in".into(),
        },
        ForgeProblem::Hidden { .. } => {
            let path = repository.map_or("this repository", |found| &found.path);
            format!("GitHub won't show {path}").into()
        }
        ForgeProblem::RateLimited { me: Some(_), .. } => "GitHub's hourly limit is used up".into(),
        // This can be the limit on how fast they come, which isn't hourly.
        ForgeProblem::RateLimited { me: None, .. } => "Too many requests to GitHub".into(),
        ForgeProblem::Offline => "Can't reach GitHub".into(),
    }
}

impl SignIn {
    /// Says why `what`, such as "the list", isn't there. Only some problems can be over right
    /// away, and [`can_try_again`] says which.
    pub fn card(
        &self,
        what: &str,
        problem: &ForgeProblem,
        repository: Option<&ForgeRepository>,
        now: SystemTime,
        narrow: bool,
        cx: &App,
    ) -> ProblemCard {
        let title = match problem {
            ForgeProblem::NoToken { .. } => "Sign in to GitHub".into(),
            _ => title(problem, repository),
        };
        let card = ProblemCard::new("forge-problem", title);
        let step = step(problem);
        if let Some(running) = step.and(self.running()) {
            let status = match running {
                Step::Install(_) => "Installing, in a terminal",
                Step::SignIn => "Signing in, in a terminal",
            };
            let show = button("show-terminal", "Show terminal", IconName::SquareTerminal)
                .on_click(self.asks(Ask::ShowTerminal));
            return card
                .detail(format!("Finish in the terminal and {what} loads here."))
                .way(cli(status).busy().button(show));
        }
        let card = card.detail(detail(what, problem, repository, now, cx));
        let status = match problem {
            ForgeProblem::NoToken { cli } => match cli {
                ForgeCli::Installed => "Installed, signed out".into(),
                ForgeCli::Missing { .. } => "Not installed".into(),
            },
            ForgeProblem::Refused {
                token: TokenSource::Cli,
            } => "Its sign-in was refused".into(),
            ForgeProblem::Hidden {
                me,
                token: TokenSource::Cli,
            } => format!("Signed in as {me}"),
            _ => return card,
        };
        let cli = cli(status);
        let cli = match step {
            Some(step) => self.runs(step, cli, cx),
            None => {
                let label = match narrow {
                    true => "Open its site",
                    false => "Open cli.github.com",
                };
                let open = button("get-gh", label, IconName::Globe);
                cli.button(open.on_click(|_, cx| cx.open_url("https://cli.github.com")))
            }
        };
        match problem {
            ForgeProblem::NoToken { .. } => card
                .way(app())
                .way(cli)
                .note("Or set GH_TOKEN and reopen Tarkka."),
            _ => card.way(cli),
        }
    }

    /// Adds the command of `step` to `way`, and a button that runs it where there are terminals.
    fn runs(&self, step: Step, way: Way, cx: &App) -> Way {
        let way = way.command(step.command());
        let terminals = Terminals::try_global(cx);
        if !terminals.is_some_and(|terminals| terminals.read(cx).available()) {
            return way;
        }
        let label = match step {
            Step::Install(_) => "Install",
            Step::SignIn => "Run in terminal",
        };
        let run = button("run-in-terminal", label, IconName::SquareTerminal);
        way.button(run.on_click(self.asks(Ask::Run(step))))
    }
}

fn button(id: &'static str, label: &'static str, icon: IconName) -> Button {
    let button = Button::new(id, label).icon(icon);
    button.style(ButtonStyle::Outline)
}

fn cli(status: impl Into<SharedString>) -> Way {
    Way::new(IconName::SquareTerminal, "GitHub CLI", status)
}

/// Signing in without the command line tool, which Tarkka can't do yet.
fn app() -> Way {
    let status = "Opens your browser. Works with single sign-on.";
    Way::new(IconName::GitPullRequest, "GitHub app", status)
        .button(Button::new("connect-app", "Coming soon").disabled(true))
}

fn detail(
    what: &str,
    problem: &ForgeProblem,
    repository: Option<&ForgeRepository>,
    now: SystemTime,
    cx: &App,
) -> String {
    match problem {
        ForgeProblem::NoToken { .. } => {
            "Tarkka reads pull requests with your GitHub sign-in.".into()
        }
        ForgeProblem::Refused { token } => match token {
            TokenSource::Variable(_) => {
                "It expired or was revoked. Set a new one and reopen Tarkka.".into()
            }
            TokenSource::Cli => "It expired or was revoked.".into(),
        },
        ForgeProblem::Hidden { me, token } => {
            let owner = repository.and_then(|found| found.path.split('/').next());
            let owner = owner.unwrap_or("its organization");
            match token {
                TokenSource::Variable(name) => format!(
                    "It may have moved, or {me} may not have access. If {owner} uses single \
                     sign-on, the token in {name} has to be authorized there."
                ),
                TokenSource::Cli => format!(
                    "It may have moved, or {me} may not have access. If {owner} uses single \
                     sign-on, sign in again to authorize it."
                ),
            }
        }
        ForgeProblem::RateLimited { until, me } => {
            let shared = (me.as_ref())
                .map(|me| format!(" Everything signed in as {me} shares the limit."))
                .unwrap_or_default();
            let at = Desktop::global(cx).clock(*until);
            let left = minutes_left(now, *until);
            format!("Tarkka reads {what} at {at}, in {left}.{shared}")
        }
        ForgeProblem::Offline => "Check your internet connection.".into(),
    }
}

/// Whether reading again right now can go another way. After signing in, coming back to the page
/// reads it, and a variable is only read when Tarkka starts.
pub(crate) fn can_try_again(problem: &ForgeProblem) -> bool {
    matches!(problem, ForgeProblem::Hidden { .. } | ForgeProblem::Offline)
}

/// Counts the minute that has begun, and at least one.
fn minutes_left(now: SystemTime, until: SystemTime) -> String {
    let left = until.duration_since(now).unwrap_or_default();
    match left.as_secs_f32() / 60. {
        minutes if minutes <= 1. => "1 minute".into(),
        minutes => format!("{} minutes", minutes.ceil()),
    }
}
