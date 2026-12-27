//! Finding the pull request to look at, with a panel of filters and the page that lists what the
//! picked one matches.

mod columns;
mod filter;
mod filter_bar;
mod finder;
mod for_you;
mod header;
mod held;
mod hover;
mod look;
#[cfg(feature = "mocks")]
mod mocks;
mod page;
mod panel;
mod reading;
mod row;
mod saved;
mod stack;
mod unread;

use components::Callback;
use gpui::{App, AppContext, Entity, SharedString};
use model::Projects;

#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;

use self::panel::FiltersPanel;
pub(crate) use self::{filter_bar::bind_keys, finder::Finder, page::Page, saved::declare_settings};

/// Both show what `finder` finds. `run` runs a command in a new terminal.
pub(crate) fn views(
    finder: Entity<Finder>,
    projects: Entity<Projects>,
    run: Callback<SharedString>,
    cx: &mut App,
) -> (Entity<FiltersPanel>, Entity<Page>) {
    let panel = cx.new(|cx| FiltersPanel::new(finder.clone(), cx));
    let page = cx.new(|cx| Page::new(finder, projects, run, cx));
    (panel, page)
}
