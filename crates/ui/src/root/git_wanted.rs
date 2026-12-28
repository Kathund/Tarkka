//! What the landing screen shows in place of the palette while there's no Git to use, since nothing
//! opens without one: why, with each way to fix it, and the terminal a fix runs in.

use std::mem;

use gpui::{
    AnyElement, App, Context, Entity, Focusable as _, ScrollHandle, SharedString, Subscription,
    Window, div, prelude::*,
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
    /// Whether there was no Git to use when the window last heard.
    missing: bool,
    fix: Option<Fix>,
    pub(super) scroll: ScrollHandle,
}

impl GitWanted {
    pub(super) fn new(projects: &Projects) -> Self {
        Self {
            missing: projects.git_problem().is_some(),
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
    /// installed or removed meanwhile. A fix that's running has it looked for once it ends, so an
    /// install isn't cut short by the Git it has already put there.
    pub(super) fn look_for_git(&self, cx: &mut Context<Self>) {
        let fixing = self.git_wanted.fix.as_ref().is_some_and(|fix| fix.running);
        if matches!(self.screen, Screen::Landing) && !fixing {
            self.check_git(cx);
        }
    }

    fn check_git(&self, cx: &mut Context<Self>) {
        self.projects
            .update(cx, |projects, cx| projects.check_git(cx).detach());
    }

    /// Whether the card is in the palette's place.
    pub(super) fn wants_git(&self, cx: &App) -> bool {
        matches!(self.screen, Screen::Landing) && self.projects.read(cx).git_problem().is_some()
    }

    /// Swaps the palette and the card on the landing screen once Git goes or is there again.
    pub(super) fn follow_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let missing = self.projects.read(cx).git_problem().is_some();
        if mem::replace(&mut self.git_wanted.missing, missing) == missing {
            return;
        }
        if !missing {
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
        let watching = cx.observe(&terminal, |this, terminal, cx| {
            let running = terminal.read(cx).is_running();
            if let Some(fix) = &mut this.git_wanted.fix
                && mem::replace(&mut fix.running, running) != running
            {
                cx.notify();
                if !running {
                    this.check_git(cx);
                }
            }
        });
        let close = view_callback(cx, |this: &mut Self, _, cx| this.end_fix(cx));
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
