//! The pull request list in the sample project's window, on invented pull requests.

use std::time::Duration;

use components::IconName;
use gpui::{AnyView, App, AppContext, Context, Entity, Window};
use mock::Mock;
use model::{
    ForgeProblem, PullRequestList, PullRequests, Unread,
    fixtures::{TARKKA, as_of, just_read, pull_requests},
};

use theme::{DensityPreset, Theme};

use super::{
    filter::{By, Filter, Size, State, Value},
    finder::{Finder, Kind, Place},
    hover::Spot,
    look::{GREEN, Look},
    page::{Menu, Page},
    row::RowId,
};
use crate::{mock_window, popover::PopoverHost};

/// Its index in `look::COLORS`.
const PURPLE: usize = 6;
/// How many are read in the mocks of a list that's being read.
const READ: usize = 50;

pub(crate) fn mocks() -> Vec<Mock> {
    vec![
        mock_window::mock("pull_requests", "all_open", |window, cx| {
            busy(|_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "for_you", |window, cx| {
            busy(|page, _, cx| go(page, Place::ForYou, cx), window, cx)
        }),
        mock_window::mock("pull_requests", "own_filter_changed", |window, cx| {
            busy(
                |page, _, cx| {
                    show_own(page, cx);
                    set(page, Value::State(State::Ready), cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "long_filter_name", |window, cx| {
            busy(
                |page, _, cx| {
                    set(page, Value::Label("From a harbor".into()), cx);
                    set(page, Value::Folder("berths".into()), cx);
                    set(page, Value::Size(Size { from: 3, to: 6 }), cx);
                    page.narrow(|filter| filter.text = "Berths:".into(), cx);
                    page.finder.update(cx, |finder, cx| finder.save(cx));
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "picking_an_icon", |window, cx| {
            busy(
                |page, window, cx| {
                    show_own(page, cx);
                    page.open_popover(Menu::Icon, window, cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "new_filter", |window, cx| {
            busy(
                |page, _, cx| page.finder.update(cx, |finder, cx| finder.start_new(cx)),
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "suggested_filter", |window, cx| {
            busy(
                |page, _, cx| {
                    let quick = page.finder.read(cx).entries(Kind::Suggested);
                    let place = Place::Filter(quick.map(|entry| entry.id).next().unwrap());
                    go(page, place, cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "picking_an_author", |window, cx| {
            busy(
                |page, window, cx| page.open_filter(By::Author, window, cx),
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "picking_a_base", |window, cx| {
            busy(
                |page, window, cx| {
                    set(page, Value::Base("main".into()), cx);
                    page.open_filter(By::Base, window, cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "picking_a_size", |window, cx| {
            busy(
                |page, window, cx| {
                    set(page, Value::Size(Size { from: 3, to: 6 }), cx);
                    page.open_filter(By::Size, window, cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "searching", |window, cx| {
            busy(
                |page, _, cx| page.narrow(|filter| filter.text = "ramp".into(), cx),
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "nothing_matches", |window, cx| {
            busy(
                |page, _, cx| {
                    set(page, Value::Author("vera".into()), cx);
                    set(page, Value::State(State::Conflicts), cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "hovering_a_stack", |window, cx| {
            busy(|page, _, _| hover(page, Spot::Stack, 891), window, cx)
        }),
        // The labels are always there on two lines, so this is on one.
        mock_window::fixed("pull_requests", "hovering_a_title", |window, cx| {
            cx.set_global(DensityPreset::Dense.density());
            busy(|page, _, _| hover(page, Spot::Title, 904), window, cx)
        }),
        mock_window::mock("pull_requests", "first_read", |window, cx| {
            with_filters(PullRequestList::asked(), |_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "loading", |window, cx| {
            loading(|_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "loading_a_filter", |window, cx| {
            loading(|page, _, cx| show_own(page, cx), window, cx)
        }),
        mock_window::mock("pull_requests", "nothing_matches_yet", |window, cx| {
            loading(
                |page, _, cx| {
                    set(page, Value::Author("vera".into()), cx);
                    set(page, Value::State(State::Conflicts), cx);
                },
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "picking_while_loading", |window, cx| {
            loading(
                |page, window, cx| page.open_filter(By::Author, window, cx),
                window,
                cx,
            )
        }),
        mock_window::mock("pull_requests", "for_you_loading", |window, cx| {
            loading(|page, _, cx| go(page, Place::ForYou, cx), window, cx)
        }),
        mock_window::mock("pull_requests", "lost_partway", |window, cx| {
            let list = PullRequestList::partly_read(pull_requests::busy(), READ);
            let lost = list.stopped(Unread::Problem(ForgeProblem::Offline));
            with_filters(lost, |_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "reading_again", |window, cx| {
            let list = PullRequestList::read_whole(pull_requests::busy(), as_of());
            with_filters(list.asked_again(), |_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "cant_reach_github", |window, cx| {
            let read = as_of() - Duration::from_secs(2 * 60 * 60);
            let list = PullRequestList::read_whole(pull_requests::busy(), read);
            let lost = list.stopped(Unread::Problem(ForgeProblem::Offline));
            with_filters(lost, |_, _, _| {}, window, cx)
        }),
        mock_window::mock("pull_requests", "small_repository", |window, cx| {
            unfiltered(pull_requests::small(), window, cx)
        }),
        mock_window::mock("pull_requests", "none_open", |window, cx| {
            let mut none = pull_requests::small();
            none.open.clear();
            unfiltered(none, window, cx)
        }),
        mock_window::fixed("pull_requests", "light", |window, cx| {
            cx.set_global(Theme::tarkka_light());
            busy(|page, _, _| hover(page, Spot::Reviews, 902), window, cx)
        }),
        mock_window::fixed("pull_requests", "narrow", |window, cx| {
            busy(|_, _, _| {}, window, cx)
        })
        .size(980., 720.),
    ]
}

type Setup = fn(&mut Page, &mut Window, &mut Context<Page>);

fn go(page: &mut Page, place: Place, cx: &mut Context<Page>) {
    page.finder.update(cx, |finder, cx| finder.show(place, cx));
}

fn set(page: &mut Page, value: Value, cx: &mut Context<Page>) {
    page.narrow(|filter| filter.set(value), cx);
}

/// Shows the first of the two filters [`busy`] starts with.
fn show_own(page: &mut Page, cx: &mut Context<Page>) {
    let mut own = page.finder.read(cx).entries(Kind::Own);
    let place = Place::Filter(own.next().expect("busy keeps two").id);
    drop(own);
    go(page, place, cx);
}

fn hover(page: &mut Page, spot: fn(RowId) -> Spot, number: usize) {
    page.show_hovered(spot(RowId { group: 0, number }));
}

fn unfiltered(pulls: PullRequests, window: &mut Window, cx: &mut App) -> AnyView {
    let list = just_read(pulls, cx);
    let finder = cx.new(|cx| Finder::new(list, None, cx));
    shown(finder, |_, _, _| {}, window, cx)
}

fn busy(setup: Setup, window: &mut Window, cx: &mut App) -> AnyView {
    let list = PullRequestList::read_whole(pull_requests::busy(), as_of());
    with_filters(list, setup, window, cx)
}

fn loading(setup: Setup, window: &mut Window, cx: &mut App) -> AnyView {
    let list = PullRequestList::partly_read(pull_requests::busy(), READ);
    with_filters(list, setup, window, cx)
}

/// The person has made two filters.
fn with_filters(list: PullRequestList, setup: Setup, window: &mut Window, cx: &mut App) -> AnyView {
    let list = cx.new(|_| list);
    let finder = cx.new(|cx| filtered(Finder::new(list, None, cx)));
    shown(finder, setup, window, cx)
}

fn filtered(mut finder: Finder) -> Finder {
    finder.keep(
        "Berths",
        Look::new(IconName::Folder, GREEN),
        Filter::of([Value::Folder("berths".into())]),
    );
    let mut kiosks = Filter::of([Value::State(State::Ready)]);
    kiosks.text = "kiosk:".into();
    finder.keep(
        "Ready for kiosks",
        Look::new(IconName::Rocket, PURPLE),
        kiosks,
    );
    finder
}

fn shown(finder: Entity<Finder>, setup: Setup, window: &mut Window, cx: &mut App) -> AnyView {
    let tarkka = mock_window::tarkka(Some(TARKKA), window, cx);
    let view = tarkka
        .read(cx)
        .project_view()
        .expect("a project is open")
        .clone();
    let page: Entity<Page> = view.update(cx, |view, cx| view.set_pull_requests(finder, cx));
    page.update(cx, |page, cx| {
        setup(page, window, cx);
        cx.notify();
    });
    tarkka.into()
}
