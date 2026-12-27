use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{Bounds, Modifiers, ScrollDelta, TestAppContext, VisualTestContext, point};
use model::{
    ForgeProblem, PullRequestList, PullRequestLists, PullRequests,
    fixtures::{
        self, FakeForge, as_of, just_read,
        pull_requests::{branch_files, busy},
    },
};

use super::*;
use crate::{
    pull_requests::filter::{State, Value},
    test_support::{click, init, run_frames},
};

fn page(cx: &mut TestAppContext) -> (Entity<Page>, &mut VisualTestContext) {
    let list = cx.update(|cx| just_read(busy(), cx));
    page_of(list, cx)
}

fn page_of(
    list: Entity<PullRequestList>,
    cx: &mut TestAppContext,
) -> (Entity<Page>, &mut VisualTestContext) {
    init(cx);
    let projects = cx.update(|cx| {
        let projects = fixtures::projects(cx);
        cx.new(|_| projects)
    });
    let finder = cx.new(|cx| Finder::new(list, None, cx));
    let (page, cx) = cx.add_window_view(|_, cx| {
        Page::new(
            finder,
            projects,
            Rc::new(|_, _, _| {}),
            Rc::new(|_, _, _| {}),
            cx,
        )
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (page, cx)
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx
        .debug_bounds(selector)
        .unwrap_or_else(|| panic!("no {selector}"));
    click(cx, bounds.center());
    cx.run_until_parked();
}

fn filter(page: &Entity<Page>, cx: &mut VisualTestContext) -> super::super::filter::Filter {
    page.read_with(cx, |page, cx| {
        page.finder.read(cx).filter().unwrap().clone()
    })
}

fn search(page: &Entity<Page>, text: &'static str, cx: &mut VisualTestContext) {
    page.update(cx, |page, cx| {
        page.search
            .update(cx, |search, cx| search.set_text(text, cx))
    });
    cx.run_until_parked();
}

#[gpui::test]
fn typing_in_a_menu_narrows_it_and_a_click_picks(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx, "filter:Author");
    cx.simulate_input("piot");
    assert!(
        cx.debug_bounds("menu-item:leif").is_none(),
        "it isn't narrowed"
    );
    press(cx, "menu-item:piotr");
    let author = Value::Author("piotr".into());
    assert_eq!(filter(&page, cx).value(By::Author), Some(&author));
    assert!(
        cx.debug_bounds("menu-item:piotr").is_none(),
        "it's still open"
    );
}

#[gpui::test]
fn a_menu_with_no_room_leaves_its_button_in_sight_and_scrolls(cx: &mut TestAppContext) {
    use gpui::size;
    let (page, cx) = page(cx);
    let rem = cx.update(|window, _| window.rem_size());
    let last = page.read_with(cx, |page, cx| {
        let authors = Value::choices(By::Author, page.finder.read(cx).open(cx));
        authors[9].clone()
    });
    let item: &'static str = format!("menu-item:{}", last.label()).leak();
    // More room under the button, then more over it.
    for height in [270., 200.] {
        cx.simulate_resize(size(dp(480.), dp(height)).map(|side| side.to_pixels(rem)));
        press(cx, "filter:Author");
        let button = cx.debug_bounds("filter:Author").unwrap();
        let menu = cx.debug_bounds("menu").unwrap();
        let window = cx.update(|window, _| window.viewport_size());
        assert!(menu.top() >= Pixels::ZERO && menu.bottom() <= window.height);
        assert!(!menu.intersects(&button), "it covers its button");
        cx.simulate_event(ScrollEvent {
            position: menu.center(),
            delta: ScrollDelta::Lines(point(0., -50.)),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
        press(cx, item);
        assert_eq!(filter(&page, cx).value(By::Author), Some(&last));
        press(cx, "clear:Author");
    }
}

#[gpui::test]
fn enter_in_a_menu_picks_the_first_it_finds(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx, "filter:Author");
    cx.simulate_keystrokes("enter");
    assert!(filter(&page, cx).is_empty(), "nothing was typed yet");
    cx.simulate_input("piot");
    cx.simulate_keystrokes("enter");
    let author = Value::Author("piotr".into());
    assert_eq!(filter(&page, cx).value(By::Author), Some(&author));
    assert!(
        cx.debug_bounds("menu-item:piotr").is_none(),
        "it's still open"
    );
}

#[gpui::test]
fn a_filter_that_cant_narrow_shows_only_while_its_set(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    assert!(cx.debug_bounds("filter:Base").is_some());
    page.update(cx, |page, cx| {
        let mut pulls = busy();
        for pull in &mut pulls.open {
            pull.base = "main".into();
            pull.labels.clear();
        }
        let list = just_read(pulls, cx);
        page.finder.update(cx, |finder, cx| {
            *finder = Finder::new(list, None, cx);
            finder.change(|filter| filter.set(Value::Base("main".into())), cx);
            finder.change(|filter| filter.set(Value::Label("Bug".into())), cx);
        })
    });
    cx.run_until_parked();
    for (filter, clear) in [
        ("filter:Base", "clear:Base"),
        ("filter:Label", "clear:Label"),
    ] {
        press(cx, clear);
        assert!(cx.debug_bounds(filter).is_none(), "{filter} still shows");
    }
    assert!(filter(&page, cx).is_empty());
}

#[gpui::test]
fn picking_again_or_clearing_unsets_a_filter(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    press(cx, "filter:State");
    press(cx, "menu-item:Draft");
    assert_eq!(
        filter(&page, cx).value(By::State),
        Some(&Value::State(State::Draft))
    );
    press(cx, "filter:State");
    press(cx, "menu-item:Draft");
    assert!(filter(&page, cx).is_empty());
    press(cx, "filter:State");
    press(cx, "menu-item:Draft");
    press(cx, "clear:State");
    assert!(filter(&page, cx).is_empty());
    assert!(
        cx.debug_bounds("menu-item:Draft").is_none(),
        "clearing opened it"
    );
}

#[gpui::test]
fn dragging_across_the_sizes_sets_a_range_and_leaves_the_menu_open(cx: &mut TestAppContext) {
    use gpui::MouseButton;
    let (page, cx) = page(cx);
    press(cx, "filter:Size");
    let slider = cx.debug_bounds("slider:size").unwrap();
    let at = |part: f32| point(slider.left() + slider.size.width * part, slider.center().y);
    cx.simulate_mouse_move(at(0.2), None, Modifiers::none());
    cx.simulate_mouse_down(at(0.2), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(0.25), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(at(0.4), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(at(0.4), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let size = filter(&page, cx).size().unwrap();
    assert_eq!((size.from, size.to), (4, 10));
    assert!(cx.debug_bounds("slider:size").is_some(), "it closed");
}

#[gpui::test]
fn the_reviews_stay_while_the_pointer_crosses_onto_them(cx: &mut TestAppContext) {
    let (_, cx) = page(cx);
    let cell = cx.debug_bounds("reviews:902").unwrap();
    cx.simulate_mouse_move(cell.center(), None, Modifiers::none());
    cx.run_until_parked();
    let reviewer = cx.debug_bounds("reviewer:noor").expect("no reviews");
    cx.simulate_mouse_move(reviewer.center(), None, Modifiers::none());
    run_frames(cx, std::time::Duration::from_millis(400));
    assert!(cx.debug_bounds("reviewer:noor").is_some(), "they closed");
    let title = cx.debug_bounds("title:913").unwrap();
    cx.simulate_mouse_move(title.center(), None, Modifiers::none());
    run_frames(cx, std::time::Duration::from_millis(400));
    assert!(cx.debug_bounds("reviewer:noor").is_none(), "they stayed");
}

#[gpui::test]
fn scrolling_either_list_closes_the_reviews(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    for place in [Place::All, Place::ForYou] {
        page.update(cx, |page, cx| {
            page.finder.update(cx, |finder, cx| finder.show(place, cx))
        });
        cx.run_until_parked();
        let cell = cx.debug_bounds("reviews:902").unwrap().center();
        cx.simulate_mouse_move(cell, None, Modifiers::none());
        cx.run_until_parked();
        assert!(cx.debug_bounds("reviewer:noor").is_some(), "{place:?}");
        cx.simulate_event(ScrollEvent {
            position: cell,
            delta: ScrollDelta::Lines(point(0., -1.)),
            ..ScrollEvent::default()
        });
        cx.run_until_parked();
        assert!(cx.debug_bounds("reviewer:noor").is_none(), "{place:?}");
    }
}

#[gpui::test]
fn the_fields_follow_what_shows(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    search(&page, "ramp", cx);
    let finder = page.read_with(cx, |page, _| page.finder.clone());
    finder.update(cx, |finder, cx| finder.save(cx));
    let (search, name) = page.read_with(cx, |page, cx| {
        let text = |field: &Entity<TextInput>| field.read(cx).text().clone();
        (text(&page.search), text(&page.name))
    });
    assert_eq!((search.as_ref(), name.as_ref()), ("ramp", "ramp"));
    finder.update(cx, |finder, cx| finder.show(Place::All, cx));
    page.read_with(cx, |page, cx| assert_eq!(page.search.read(cx).text(), ""));
}

#[gpui::test]
fn a_row_searched_away_comes_back_without_what_it_showed(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let cell = cx.debug_bounds("reviews:902").unwrap();
    cx.simulate_mouse_move(cell.center(), None, Modifiers::none());
    cx.run_until_parked();
    assert!(cx.debug_bounds("reviewer:noor").is_some());
    search(&page, "ramp", cx);
    let bar = cx.debug_bounds("filter:State").unwrap();
    cx.simulate_mouse_move(bar.center(), None, Modifiers::none());
    search(&page, "", cx);
    assert!(cx.debug_bounds("reviewer:noor").is_none());
    page.read_with(cx, |page, _| assert_eq!(page.hovered_row, None));
}

#[gpui::test]
fn a_list_starts_at_its_top_once_it_lists_something_else(cx: &mut TestAppContext) {
    let (page, cx) = page(cx);
    let top = |cx: &mut VisualTestContext| {
        page.read_with(cx, |page, _| {
            page.lists[&Place::All].glide.handle().offset().y
        })
    };
    let scroll = |cx: &mut VisualTestContext| {
        let rows = cx.debug_bounds("pull:913").unwrap().size.height * -20.;
        page.update(cx, |page, _| page.lists[&Place::All].glide.jump_to(rows));
        assert_eq!(top(cx), rows);
    };
    scroll(cx);
    page.update(cx, |page, cx| page.finder.update(cx, |_, cx| cx.notify()));
    cx.run_until_parked();
    assert_ne!(top(cx), Pixels::ZERO, "it lists the same");
    search(&page, "a", cx);
    assert_eq!(top(cx), Pixels::ZERO);
    search(&page, "", cx);
    scroll(cx);
    page.update(cx, |page, cx| page.sort_by(Sort::Lines, cx));
    assert_eq!(top(cx), Pixels::ZERO);
}

fn author_choices(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<Value> {
    page.read_with(cx, |page, cx| {
        page.listed_choices(By::Author, &Filter::default(), cx)
    })
}

#[gpui::test]
fn the_bar_goes_once_reading_stops_or_ends(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    let mut lists = PullRequestLists::new(Some(forge.clone()));
    let list = cx.update(|cx| lists.of(&["github.com/ferry/ferry".into()], cx));
    let list = list.expect("there's a forge");
    let losing = forge.clone();
    let watching = cx.update(|cx| {
        cx.observe(&list, move |list, cx| {
            if list.read(cx).progress().is_some() {
                losing.fail(Some(ForgeProblem::Offline));
            }
        })
    });
    let (page, cx) = page_of(list, cx);
    let read = |cx: &mut VisualTestContext| {
        page.update(cx, |page, cx| page.read(cx));
        cx.run_until_parked();
    };
    read(cx);
    drop(watching);
    assert!(cx.debug_bounds("button:Try again").is_some());
    assert!(page.read_with(cx, |page, _| page.bar.is_none()));

    forge.fail(None);
    read(cx);
    assert!(cx.debug_bounds("reading:154 of 154").is_some());
    cx.executor().advance_clock(Duration::from_secs(1));
    cx.run_until_parked();
    assert!(page.read_with(cx, |page, _| page.bar.is_none()));
}

#[gpui::test]
fn moving_to_another_list_takes_the_bar_off(cx: &mut TestAppContext) {
    let list = cx.new(|_| PullRequestList::partly_read(busy(), 50));
    let (page, cx) = page_of(list, cx);
    assert!(page.read_with(cx, |page, _| page.bar.is_some()));
    let other = cx.update(|_, cx| just_read(busy(), cx));
    page.update(cx, |page, cx| {
        (page.finder).update(cx, |finder, cx| finder.set_list(other, cx))
    });
    cx.run_until_parked();
    assert!(page.read_with(cx, |page, _| page.bar.is_none()));
}

#[gpui::test]
fn an_open_menu_holds_still_while_more_are_read(cx: &mut TestAppContext) {
    let list = cx.new(|_| PullRequestList::asked());
    let (page, cx) = page_of(list.clone(), cx);
    press(cx, "filter:Author");
    assert!(author_choices(&page, cx).is_empty());

    let mut becomes = |read| {
        list.update(cx, |list, cx| {
            *list = read;
            cx.notify();
        });
        cx.run_until_parked();
        author_choices(&page, cx)
    };
    let filled = becomes(PullRequestList::partly_read(busy(), 50));
    assert!(!filled.is_empty(), "it stays empty");
    let later = becomes(PullRequestList::read_whole(busy(), as_of()));
    assert_eq!(later, filled);

    press(cx, "filter:Author");
    press(cx, "filter:Author");
    assert_ne!(author_choices(&page, cx), filled);
}

/// A page with room for a few rows, of a list that `becomes` changes.
fn short_page(
    pulls: PullRequests,
    cx: &mut TestAppContext,
) -> (Entity<Page>, &mut VisualTestContext) {
    let list = cx.new(|_| PullRequestList::read_whole(pulls, as_of()));
    let (page, cx) = page_of(list, cx);
    let rem = cx.update(|window, _| window.rem_size());
    cx.simulate_resize(gpui::size(dp(1200.), dp(420.)).map(|side| side.to_pixels(rem)));
    (page, cx)
}

fn becomes(page: &Entity<Page>, pulls: PullRequests, cx: &mut VisualTestContext) {
    let list = page.read_with(cx, |page, cx| page.finder.read(cx).list().clone());
    list.update(cx, |list, cx| {
        *list = PullRequestList::read_whole(pulls, as_of());
        cx.notify();
    });
    cx.run_until_parked();
}

fn glide(page: &Entity<Page>, cx: &mut VisualTestContext) -> SmoothScroll {
    page.read_with(cx, |page, cx| match page.lists_groups(cx) {
        true => page.groups_glide.clone(),
        false => page.lists[&page.place].glide.clone(),
    })
}

fn scroll_down(page: &Entity<Page>, cx: &mut VisualTestContext) -> Pixels {
    let glide = glide(page, cx);
    glide.jump_to(-dp(150.).to_pixels(cx.update(|window, _| window.rem_size())));
    page.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let top = glide.handle().offset().y;
    assert!(top < Pixels::ZERO, "there's nothing to scroll");
    top
}

fn row(number: usize, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.debug_bounds(format!("pull:{number}").leak())
        .unwrap_or_else(|| panic!("no row for {number}"))
}

/// The rows wholly in sight, from the top.
fn in_sight(page: &Entity<Page>, cx: &mut VisualTestContext) -> Vec<usize> {
    let within = glide(page, cx).handle().bounds();
    let mut rows: Vec<_> = (busy().open.iter())
        .filter_map(|pull| {
            let row = cx.debug_bounds(format!("pull:{}", pull.number).leak())?;
            (row.top() >= within.top() && row.bottom() <= within.bottom())
                .then_some((row.top(), pull.number))
        })
        .collect();
    rows.sort_by_key(|(top, _)| *top);
    rows.into_iter().map(|(_, number)| number).collect()
}

fn first(read: usize) -> PullRequests {
    let mut pulls = busy();
    pulls.open.truncate(read);
    pulls
}

#[gpui::test]
fn rows_that_come_and_go_leave_the_ones_in_sight(cx: &mut TestAppContext) {
    let (page, cx) = short_page(first(50), cx);
    page.update(cx, |page, cx| page.sort_by(Sort::Lines, cx));
    let scrolled = scroll_down(&page, cx);
    let rows = in_sight(&page, cx);
    let was = row(rows[0], cx);
    becomes(&page, busy(), cx);
    assert!(
        glide(&page, cx).handle().offset().y < scrolled,
        "none came in above"
    );
    assert_eq!(row(rows[0], cx), was);

    let pointed_at = in_sight(&page, cx)[2];
    let was = row(pointed_at, cx);
    cx.simulate_mouse_move(was.center(), None, Modifiers::none());
    let mut fewer = busy();
    fewer
        .open
        .retain(|pull| pull.number == pointed_at || pull.number % 2 == 0);
    becomes(&page, fewer, cx);
    assert_eq!(row(pointed_at, cx), was);
}

#[gpui::test]
fn a_group_that_comes_in_leaves_the_rows_in_sight(cx: &mut TestAppContext) {
    let mut none_wanted = busy();
    none_wanted.open.retain(|pull| !pull.wants_you);
    let (page, cx) = short_page(none_wanted.clone(), cx);
    page.update(cx, |page, cx| {
        page.finder.update(cx, |finder, cx| {
            finder.show(Place::ForYou, cx);
            finder.set_branch_files(branch_files(), cx);
        })
    });
    cx.run_until_parked();
    becomes(&page, busy(), cx);
    let top = glide(&page, cx).handle().offset().y;
    assert_eq!(top, Pixels::ZERO, "the new group is out of sight");

    becomes(&page, none_wanted, cx);
    scroll_down(&page, cx);
    let number = in_sight(&page, cx)[0];
    let was = row(number, cx);
    becomes(&page, busy(), cx);
    assert_eq!(row(number, cx), was);
}

#[gpui::test]
fn another_repositorys_list_starts_at_its_top(cx: &mut TestAppContext) {
    let (page, cx) = short_page(busy(), cx);
    scroll_down(&page, cx);
    let other = cx.update(|_, cx| just_read(busy(), cx));
    page.update(cx, |page, cx| {
        (page.finder).update(cx, |finder, cx| finder.set_list(other, cx))
    });
    cx.run_until_parked();
    assert_eq!(glide(&page, cx).handle().offset().y, Pixels::ZERO);
}
