//! Why something couldn't be read, drawn the same wherever it was wanted. When Git itself is the
//! problem, that's with each way to fix it.

use components::{Button, ButtonStyle, IconName, Problem, Way};
use gpui::{Action, App, ElementId, SharedString};
use model::{Desktop, Fix, FixStep, GitProblem, Platform, ReadError, Terminals};

/// Runs a command in a terminal, then reads the open project again, or looks for Git again on the
/// landing screen.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = project, no_json)]
pub(crate) struct RunFix(pub SharedString);

/// `title` is what couldn't be done, such as "Couldn't read changes".
pub(crate) fn problem(
    id: impl Into<ElementId>,
    title: impl Into<SharedString>,
    why: &ReadError,
    cx: &App,
) -> Problem {
    match why {
        ReadError::Git(git) => git_problem(id, git, None, cx),
        ReadError::Other(why) => Problem::new(id, title).error(Desktop::global(cx).shown_in(why)),
    }
}

/// Offers to run nothing else while `running` does.
pub(crate) fn git_problem(
    id: impl Into<ElementId>,
    git: &GitProblem,
    running: Option<&SharedString>,
    cx: &App,
) -> Problem {
    let terminals = Terminals::try_global(cx);
    let available = terminals.is_some_and(|terminals| terminals.read(cx).available());
    let runs = available && running.is_none();
    let detail = git.detail(Platform::CURRENT);
    let explained =
        Problem::new(id, git.title()).detail(Desktop::global(cx).shown_in(&detail.text));
    let ways = detail.fixes.into_iter().map(|fix| way(fix, runs, running));
    ways.fold(explained, Problem::way)
}

fn way(fix: Fix, runs: bool, running: Option<&SharedString>) -> Way {
    let icon = match fix.step {
        Some(FixStep::Open(_)) => IconName::Globe,
        _ => IconName::SquareTerminal,
    };
    let way = Way::new(icon, fix.name).about(fix.about);
    match fix.step {
        Some(FixStep::Run(commands)) => {
            let command = SharedString::from(commands.join(" && "));
            let way = way.command(command.clone());
            let way = match running == Some(&command) {
                true => way.busy(),
                false => way,
            };
            match runs {
                true => way.on_run("Run in terminal", move |window, cx| {
                    window.dispatch_action(Box::new(RunFix(command.clone())), cx)
                }),
                false => way,
            }
        }
        Some(FixStep::Open(address)) => {
            let open = Button::new("open-fix", "Open its site")
                .icon(IconName::Globe)
                .style(ButtonStyle::Outline);
            let url = format!("https://{address}");
            way.button(open.on_click(move |_, cx| cx.open_url(&url)))
        }
        None => way,
    }
}
