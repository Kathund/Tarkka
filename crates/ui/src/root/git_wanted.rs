//! What the landing screen shows in place of the palette while there's no Git to use, since nothing
//! opens without one: why, with each way to fix it, and the terminal a fix runs in.

use std::mem;

use gpui::{
    AnyElement, Context, Entity, Focusable as _, ScrollHandle, SharedString, Subscription, Window,
    div, prelude::*,
};
use model::{Desktop, GitProblem, Projects, Terminals};
use theme::{ActiveTheme, Dp, dp};

use super::{Screen, Tarkka};
use crate::{
    is_narrow,
    palette::OpenOn,
    read_error::{self, RunFix},
    terminal::{STARTING_SIZE, TerminalView},
    view_callback,
};

/// As wide as the card gets.
const WIDEST: Dp = dp(640.);
const TERMINAL_HEIGHT: Dp = dp(200.);

pub(super) struct GitWanted {
    /// Why no Git can be used. It stands while a fix runs, even once there's a Git, since the fix
    /// may not be done.
    problem: Option<GitProblem>,
    fix: Option<Fix>,
    pub(super) scroll: ScrollHandle,
}

impl GitWanted {
    pub(super) fn new(projects: &Projects) -> Self {
        Self {
            problem: projects.git_problem().cloned(),
            fix: None,
            scroll: ScrollHandle::new(),
        }
    }
}

/// A fix that runs, or ran without giving Tarkka a Git to use.
struct Fix {
    command: SharedString,
    terminal: Entity<TerminalView>,
    running: bool,
    _watching: Subscription,
}

impl Tarkka {
    /// Looks again when someone comes back to the landing screen, since Git may have been
    /// installed or removed meanwhile.
    pub(super) fn look_for_git(&self, cx: &mut Context<Self>) {
        if let Screen::Landing = self.screen {
            self.check_git(cx);
        }
    }

    fn check_git(&self, cx: &mut Context<Self>) {
        self.projects
            .update(cx, |projects, cx| projects.check_git(cx).detach());
    }

    /// What the card in the palette's place says, if it's there.
    pub(super) fn git_wanted(&self) -> Option<&GitProblem> {
        let landing = matches!(self.screen, Screen::Landing);
        self.git_wanted.problem.as_ref().filter(|_| landing)
    }

    /// Swaps the palette and the card on the landing screen once Git goes or is there again, and
    /// any fix has ended.
    pub(super) fn follow_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let problem = self.projects.read(cx).git_problem().cloned();
        let found = problem.is_none();
        let fixing = self.git_wanted.fix.as_ref().is_some_and(|fix| fix.running);
        if self.git_wanted.problem == problem || (found && fixing) {
            return;
        }
        cx.notify();
        let shown = mem::replace(&mut self.git_wanted.problem, problem);
        if shown.is_some() != found {
            return;
        }
        if found {
            self.end_fix(cx);
        }
        if matches!(self.screen, Screen::Landing) && self.settings.is_none() {
            self.open_palette(OpenOn::StartingTab, window, cx);
        }
    }

    pub(super) fn run_fix(
        &mut self,
        RunFix(command): &RunFix,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_fix(cx);
        let home = Desktop::global(cx).home.unwrap_or_else(|| "/".into());
        let terminal = Terminals::global(cx).update(cx, |terminals, cx| {
            terminals.run_apart(home, command.to_string(), STARTING_SIZE, cx)
        });
        let Some(terminal) = terminal else {
            return;
        };
        let watching = cx.observe_in(&terminal, window, |this, terminal, window, cx| {
            let running = terminal.read(cx).is_running();
            if let Some(fix) = &mut this.git_wanted.fix
                && mem::replace(&mut fix.running, running) != running
            {
                cx.notify();
                if !running {
                    this.follow_git(window, cx);
                    this.check_git(cx);
                }
            }
        });
        let close = view_callback(cx, |this: &mut Self, window, cx| {
            this.end_fix(cx);
            this.follow_git(window, cx);
        });
        let terminal = cx.new(|cx| TerminalView::new(terminal, window, cx).on_close(close));
        window.focus(&terminal.focus_handle(cx), cx);
        self.git_wanted.scroll.scroll_to_bottom();
        self.git_wanted.fix = Some(Fix {
            command: command.clone(),
            terminal,
            running: true,
            _watching: watching,
        });
        cx.notify();
    }

    fn end_fix(&mut self, cx: &mut Context<Self>) {
        if let Some(fix) = self.git_wanted.fix.take() {
            let terminal = fix.terminal.read(cx).terminal().clone();
            Terminals::global(cx).update(cx, |terminals, cx| terminals.end(&terminal, cx));
            cx.notify();
        }
    }

    pub(super) fn git_card(
        &self,
        problem: &GitProblem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let colors = &cx.theme().colors;
        let fix = self.git_wanted.fix.as_ref();
        let running = fix.filter(|fix| fix.running).map(|fix| &fix.command);
        let card = read_error::git_problem("git-wanted", problem, running, cx)
            .narrow(is_narrow(window))
            .on_retry(view_callback(cx, |this: &mut Self, _, cx| {
                this.check_git(cx)
            }));
        let terminal = fix.map(|fix| {
            div()
                .flex()
                .flex_col()
                .flex_none()
                .h(TERMINAL_HEIGHT)
                .rounded(cx.density().radius_lg)
                .overflow_hidden()
                .border_1()
                .border_color(colors.border)
                .child(fix.terminal.clone())
        });
        div()
            .debug_selector(|| "git-wanted".into())
            .flex()
            .flex_col()
            .flex_none()
            .gap_4()
            .w_full()
            .max_w(WIDEST)
            .child(card)
            .children(terminal)
            .into_any_element()
    }
}
