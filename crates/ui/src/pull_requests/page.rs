//! The page beside the panel, and the list of the pull requests it finds.

use std::{collections::HashMap, mem, ops::Range, time::SystemTime};

use components::{PanelMessage, SmoothScroll};
use gpui::{
    App, Context, Div, Entity, EntityId, FocusHandle, Focusable, Pixels, ScrollEvent, SharedString,
    UniformListScrollHandle, Window, div, prelude::*, uniform_list,
};
use model::{Projects, Unread};
use theme::{ActiveTheme, Dp, Typeset, dp};

use super::{
    columns::{Columns, Fit},
    filter::{By, Filter},
    filter_bar::Choices,
    finder::{Finder, Place},
    held::Held,
    hover::Hovered,
    reading::ReadingBar,
    row::RowId,
};
use crate::{
    popover::{self, Popover, PopoverHost},
    text_input::{Changed, TextInput},
    view_callback,
};

pub(super) const CONTEXT: &str = "PullRequests";
const WIDEST: Dp = dp(1120.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sort {
    /// The one updated last first.
    Updated,
    /// The smallest first.
    Lines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Menu {
    Filter(By),
    /// The icon beside a filter's name.
    Icon,
}

/// Where a list is scrolled to, which each place keeps while it lists the same.
struct List {
    scroll: UniformListScrollHandle,
    glide: SmoothScroll,
    held: Held,
    filter: Filter,
    sort: Sort,
}

impl Default for List {
    fn default() -> Self {
        let scroll = UniformListScrollHandle::new();
        Self {
            glide: SmoothScroll::uniform_list(&scroll),
            scroll,
            held: Held::default(),
            filter: Filter::default(),
            sort: Sort::Updated,
        }
    }
}

pub(crate) struct Page {
    pub(super) finder: Entity<Finder>,
    /// Read for the time, which mocks hold still.
    projects: Entity<Projects>,
    focus_handle: FocusHandle,
    pub(super) search: Entity<TextInput>,
    pub(super) name: Entity<TextInput>,
    /// Narrows the choices in the open filter's menu.
    pub(super) find: Entity<TextInput>,
    pub(super) menu: Popover<Menu>,
    /// What the open filter's menu lists.
    pub(super) choices: Choices,
    pub(super) bar: Option<ReadingBar>,
    pub(super) columns: Columns,
    pub(super) sort: Sort,
    pub(super) hovered: Option<Hovered>,
    pub(super) hovered_row: Option<RowId>,
    /// The repository's list that `lists` and the groups are scrolled in.
    scrolled: EntityId,
    lists: HashMap<Place, List>,
    pub(super) groups_glide: SmoothScroll,
    pub(super) groups_held: Held,
    /// The place `listed` is for.
    place: Place,
    /// The pull requests listed, by their index among the open ones.
    pub(super) listed: Vec<usize>,
}

impl Focusable for Page {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl PopoverHost<Menu> for Page {
    fn popover(&mut self) -> &mut Popover<Menu> {
        &mut self.menu
    }
}

impl Page {
    pub fn new(finder: Entity<Finder>, projects: Entity<Projects>, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &'static str, cx: &mut Context<Self>| {
            cx.new(|cx| {
                let mut input = TextInput::new(cx);
                input.set_placeholder(placeholder, cx);
                input
            })
        };
        let search = input("Search", cx);
        let name = input("Name this filter", cx);
        let find = input("Find", cx);
        cx.observe(&finder, |page, _, cx| page.follow_finder(cx))
            .detach();
        cx.subscribe(&search, |page, search, _: &Changed, cx| {
            let text = search.read(cx).text().clone();
            page.narrow(|filter| filter.text = text, cx);
        })
        .detach();
        cx.subscribe(&name, |page, name, _: &Changed, cx| {
            let name = name.read(cx).text().clone();
            page.finder.update(cx, |finder, cx| finder.rename(name, cx));
        })
        .detach();
        cx.subscribe(&find, |_, _, _: &Changed, cx| cx.notify())
            .detach();
        let mut page = Self {
            scrolled: finder.read(cx).list().entity_id(),
            finder,
            projects,
            focus_handle: cx.focus_handle(),
            search,
            name,
            find,
            menu: Popover::default(),
            choices: Choices::default(),
            bar: None,
            columns: Columns::default(),
            sort: Sort::Updated,
            hovered: None,
            hovered_row: None,
            lists: HashMap::new(),
            groups_glide: SmoothScroll::new(),
            groups_held: Held::default(),
            place: Place::All,
            listed: Vec::new(),
        };
        page.follow_finder(cx);
        page
    }

    /// Leaves a field alone when it says that already.
    fn follow_finder(&mut self, cx: &mut Context<Self>) {
        let finder = self.finder.read(cx);
        let text = finder.filter().map(|filter| filter.text.clone());
        let name = finder.entry().map(|entry| entry.name.clone());
        for (field, text) in [(&self.search, text), (&self.name, name)] {
            if let Some(text) = text.filter(|text| text != field.read(cx).text()) {
                field.update(cx, |field, cx| field.set_text(text, cx));
            }
        }
        let list = self.finder.read(cx).list().entity_id();
        if mem::replace(&mut self.scrolled, list) != list {
            self.lists.clear();
            self.groups_glide = SmoothScroll::new();
            self.groups_held.forget();
        }
        self.follow_reading(cx);
        self.fill_choices(cx);
        self.update_listed(cx);
    }

    pub(super) fn sort_by(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.sort = sort;
        self.update_listed(cx);
    }

    pub(super) fn narrow(&self, change: impl FnOnce(&mut Filter), cx: &mut Context<Self>) {
        self.finder
            .update(cx, |finder, cx| finder.change(change, cx));
    }

    pub fn now(&self, cx: &App) -> SystemTime {
        self.projects.read(cx).now()
    }

    /// Reads the list again, or the rest of it.
    pub(super) fn read(&mut self, cx: &mut Context<Self>) {
        let (list, now) = (self.finder.read(cx).list().clone(), self.now(cx));
        list.update(cx, |list, cx| list.read(now, cx));
    }

    /// Shows in place of a list with nothing read of it.
    fn nothing_read(&self, cx: &Context<Self>) -> Div {
        let failed = |why: SharedString| {
            PanelMessage::failed("pull-requests-unread", "Couldn't read pull requests", why)
                .on_retry(view_callback(cx, |page: &mut Self, _, cx| page.read(cx)))
        };
        let message = match self.finder.read(cx).list().read(cx).unread() {
            None => PanelMessage::loading("reading-pull-requests", "Reading pull requests"),
            Some(Unread::NotOnForge) => return nothing("This project isn't on GitHub", cx),
            Some(Unread::Problem(problem)) => failed(problem.to_string().into()),
            Some(Unread::Failed(why)) => failed(why.clone()),
        };
        div().flex_1().min_h_0().child(message)
    }

    /// For you shows groups instead of one list.
    pub fn lists_groups(&self, cx: &App) -> bool {
        self.finder.read(cx).place() == Place::ForYou
    }

    fn update_listed(&mut self, cx: &mut Context<Self>) {
        let finder = self.finder.read(cx);
        let open = finder.open(cx);
        let moved = finder.place() != self.place;
        self.place = finder.place();
        let list = self.lists.entry(self.place).or_default();
        let filter = finder.filter().cloned().unwrap_or_default();
        let narrowed = !filter.finds_same_as(&list.filter) || self.sort != list.sort;
        if narrowed {
            list.glide.jump_to(Pixels::ZERO);
            list.held.forget();
            list.filter = filter;
            list.sort = self.sort;
        }
        self.listed = match finder.filter() {
            Some(filter) => (0..open.len())
                .filter(|&index| filter.matches(&open[index]))
                .collect(),
            None => Vec::new(),
        };
        if self.sort == Sort::Lines {
            self.listed.sort_by_key(|&index| open[index].lines());
        }
        // A row that's gone never says the pointer left it.
        if moved || narrowed {
            self.hovered = None;
            self.hovered_row.take_if(|row| {
                moved || !(self.listed.iter()).any(|&index| open[index].number == row.number)
            });
        }
        cx.notify();
    }

    fn hold_rows(&mut self, window: &Window, cx: &Context<Self>) {
        let height = Self::row_height(cx.density()).to_pixels(window.rem_size());
        let open = self.finder.read(cx).open(cx);
        let rows = self.listed.iter().enumerate().map(|(at, &index)| {
            let number = open[index].number;
            (RowId { group: 0, number }, height * at)
        });
        let rows = rows.collect();
        let list = self.lists.entry(self.place).or_default();
        let newest_first = self.sort == Sort::Updated;
        list.held
            .hold(rows, self.hovered_row, newest_first, &list.glide);
    }

    fn list(&mut self, window: &Window, cx: &mut Context<Self>) -> Div {
        let place = self.place;
        let body = div().relative().flex_1().min_h_0();
        let more = self.on_the_way(cx);
        if self.listed.is_empty() {
            let whole = self.finder.read(cx).list().read(cx).is_whole();
            let says = match whole {
                true => "Nothing matches",
                false => "Nothing matches yet",
            };
            return body
                .child(nothing(says, cx))
                .children(more.map(|more| more.pt_2()));
        }
        self.hold_rows(window, cx);
        let id = SharedString::from(format!("{place:?}"));
        let list = self.lists.entry(place).or_default();
        body.child(
            uniform_list(
                id,
                self.listed.len() + usize::from(more.is_some()),
                cx.processor(|page, range, _, cx| page.rows(range, cx)),
            )
            .size_full()
            .track_scroll(&list.scroll),
        )
        .child(wheel_layer(&list.glide, cx))
    }

    fn rows(&mut self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<Div> {
        let open = self.finder.read(cx).open(cx);
        range
            .filter_map(|at| {
                if at == self.listed.len() {
                    return Some(
                        self.on_the_way(cx)?
                            .w_full()
                            .h(Self::row_height(cx.density())),
                    );
                }
                let pull = &open[*self.listed.get(at)?];
                let id = RowId {
                    group: 0,
                    number: pull.number,
                };
                let row = self
                    .row(id, at % 2 == 1, pull, None, cx)
                    .border_x_1()
                    .border_color(cx.theme().colors.border)
                    .when(at + 1 == self.listed.len(), |row| {
                        row.border_b_1().rounded_b(cx.density().radius_lg)
                    });
                // The list lays each row out on its own, without the margins that center one.
                Some(
                    div()
                        .flex()
                        .w_full()
                        .justify_center()
                        .child(centered().child(row)),
                )
            })
            .collect()
    }
}

/// Goes over rows that `glide` scrolls. Scrolling moves the row under the pointer out from under
/// what it shows, so that closes.
pub(super) fn wheel_layer(glide: &SmoothScroll, cx: &Context<Page>) -> impl IntoElement {
    glide.wheel_layer_then(
        cx,
        cx.listener(|page, _: &ScrollEvent, _, cx| {
            page.hovered = None;
            cx.notify();
        }),
    )
}

/// Keeps a row's ends close enough to read across, with the rest of a wide window empty on both
/// sides.
pub(super) fn centered() -> Div {
    div()
        .flex()
        .flex_none()
        .flex_col()
        .w_full()
        .max_w(WIDEST)
        .mx_auto()
        .px_5()
}

pub(super) fn nothing(says: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .justify_center()
        .pt_12()
        .typeset(cx.density().body)
        .text_color(cx.theme().colors.text_muted)
        .child(says)
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = Dp::from_pixels(window.viewport_size().width, window.rem_size());
        self.columns.fit(Fit::of(width, cx.density()));
        let read = self.finder.read(cx).pulls(cx).is_some();
        let none = read && self.finder.read(cx).open(cx).is_empty();
        let groups = self.lists_groups(cx);
        let page = div()
            .id("pull-requests")
            .key_context(CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(Self::pick_found))
            .on_action(popover::close_on_escape::<Menu, _>(cx))
            .flex()
            .flex_1()
            .flex_col()
            .min_w_0()
            .bg(cx.theme().colors.surface_app)
            .child(centered().child(self.header(window, cx)));
        let failed = !read && self.finder.read(cx).list().read(cx).unread().is_some();
        let page = match groups || none || failed {
            true => page,
            false => page
                .child(centered().child(self.filter_bar(window, cx)))
                .child(
                    centered().child(
                        self.headings(0, "Title", false, cx)
                            .h(cx.density().row_height + dp(4.))
                            .pl_6()
                            .rounded_t(cx.density().radius_lg)
                            .border_1()
                            .border_color(cx.theme().colors.border),
                    ),
                ),
        };
        match (read, groups) {
            (false, _) => page.child(self.nothing_read(cx)),
            (true, true) => page.child(self.groups(window, cx)),
            (true, false) if none => page.child(nothing("No open pull requests", cx)),
            (true, false) => page.child(self.list(window, cx)),
        }
    }
}

#[cfg(test)]
mod tests;
