//! The worktree's terminals in the main view: showing one in its tab, starting one and ending one.

use gpui::{App, AppContext, Context, Entity, Focusable, SharedString, Window};
use model::{GridSize, Terminal, Terminals};

use super::{MainView, tabs::Tab};
use crate::{
    sign_in::{SignIn, Step},
    terminal::TerminalView,
};

/// The size a shell starts at, until the main view lays it out.
const STARTING_SIZE: GridSize = GridSize { rows: 24, cols: 80 };

impl MainView {
    pub(crate) fn shown_terminal(&self, cx: &App) -> Option<Entity<Terminal>> {
        let view = self
            .halves
            .used()
            .tabs
            .selected()?
            .item_view::<TerminalView>()?;
        Some(view.read(cx).terminal().clone())
    }

    /// Starts one when the worktree has none.
    pub(crate) fn show_last_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let terminals = Terminals::global(cx);
        let last = terminals
            .read(cx)
            .in_worktree(&self.worktree.path)
            .first()
            .cloned();
        match last {
            Some(terminal) => self.show_terminal(terminal, window, cx),
            None => self.open_terminal(window, cx),
        }
    }

    pub(crate) fn open_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let worktree = self.worktree.path.clone();
        let terminal = Terminals::global(cx).update(cx, |terminals, cx| {
            terminals.open(&worktree, STARTING_SIZE, cx)
        });
        if let Some(terminal) = terminal {
            self.show_terminal(terminal, window, cx);
        }
    }

    /// Runs `command` in a terminal of its own.
    pub(crate) fn run_command(
        &mut self,
        command: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Terminal>> {
        let worktree = self.worktree.path.clone();
        let terminal = Terminals::global(cx).update(cx, |terminals, cx| {
            terminals.open_running(&worktree, command.into(), STARTING_SIZE, cx)
        })?;
        self.show_terminal(terminal.clone(), window, cx);
        Some(terminal)
    }

    /// Runs `step` in a terminal of its own, in place of the last step's once that has ended.
    pub(crate) fn run_step(
        &mut self,
        step: Step,
        sign_in: &Entity<SignIn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let last = sign_in.read(cx).terminal().cloned();
        if let Some(last) = last.filter(|last| !last.read(cx).is_running()) {
            self.end_terminal(&last, cx);
        }
        let worktree = self.worktree.path.clone();
        let terminal = Terminals::global(cx).update(cx, |terminals, cx| {
            terminals.open_running(&worktree, step.command().into(), STARTING_SIZE, cx)
        });
        if let Some(terminal) = terminal {
            sign_in.update(cx, |sign_in, cx| sign_in.follow(step, terminal.clone(), cx));
            self.sign_in = Some(sign_in.clone());
            self.show_terminal(terminal, window, cx);
        }
    }

    pub(crate) fn show_terminal(
        &mut self,
        terminal: Entity<Terminal>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        Terminals::global(cx).update(cx, |terminals, cx| terminals.used(&terminal, cx));
        let view = match self.terminal_tab(&terminal, cx) {
            Some(view) => view,
            None => {
                let sign_in = self.sign_in.clone();
                cx.new(|cx| TerminalView::new(terminal, window, cx).signing_in(sign_in))
            }
        };
        self.open_tab(view.clone(), cx);
        window.focus(&view.focus_handle(cx), cx);
    }

    pub(crate) fn end_terminal(&mut self, terminal: &Entity<Terminal>, cx: &mut Context<Self>) {
        Terminals::global(cx).update(cx, |terminals, cx| terminals.end(terminal, cx));
        let shows = |tab: &Tab, cx: &App| {
            tab.item_view::<TerminalView>()
                .is_some_and(|view| view.read(cx).terminal() == terminal)
        };
        self.close_tabs(shows, cx);
    }

    fn terminal_tab(&self, terminal: &Entity<Terminal>, cx: &App) -> Option<Entity<TerminalView>> {
        (self.halves.tabs())
            .filter_map(Tab::item_view::<TerminalView>)
            .find(|view| view.read(cx).terminal() == terminal)
    }
}
