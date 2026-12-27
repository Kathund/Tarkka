use gpui::{Entity, TestAppContext, VisualTestContext, size};
use model::fixtures::reading;

use crate::{
    reading::{
        ReadingView,
        tests::{draft, page_of, settle},
    },
    test_support::{click, px, secondary},
};

const FOLDED: f32 = 500.;
const BESIDE: f32 = 1400.;

fn small_page(cx: &mut TestAppContext) -> (Entity<ReadingView>, &mut VisualTestContext) {
    page_of(|cx| (reading::everyday(cx), Vec::new()), FOLDED, cx)
}

fn shows_list(cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds("reading-files").is_some()
}

fn click_on(selector: &'static str, cx: &mut VisualTestContext) {
    let at = cx.debug_bounds(selector).expect(selector);
    click(cx, at.center());
    settle(cx);
}

fn press(keys: &str, cx: &mut VisualTestContext) {
    cx.simulate_keystrokes(keys);
    settle(cx);
}

fn text(view: &Entity<ReadingView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| Some(view.written(cx)?.0))
}

fn resize(width: f32, cx: &mut VisualTestContext) {
    cx.simulate_resize(size(px(width), px(900.)));
    settle(cx);
}

#[gpui::test]
fn finding_a_file_opens_the_folded_list_until_one_is_picked(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    assert!(!shows_list(cx));
    press(&secondary("p"), cx);
    assert!(shows_list(cx));
    let file = view.read_with(cx, |view, _| view.files.len() - 1);
    let name = view.read_with(cx, |view, _| view.files[file].file.change.name());
    cx.simulate_input(&name);
    press("enter", cx);
    assert!(!shows_list(cx));
    view.update_in(cx, |view, window, _| {
        assert_eq!(view.current_file(), Some(file));
        assert!(view.focus_handle.is_focused(window));
    });
}

#[gpui::test]
fn a_click_beside_the_list_closes_it(cx: &mut TestAppContext) {
    let (_, cx) = small_page(cx);
    click_on("icon-button:Show files", cx);
    assert!(shows_list(cx));
    click_on("beside-files", cx);
    assert!(!shows_list(cx));
}

#[gpui::test]
fn escape_closes_the_list_and_the_search_in_it_at_once(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    press(&secondary("p"), cx);
    cx.simulate_input("boat");
    press("escape", cx);
    assert!(!shows_list(cx));
    assert!(!view.read_with(cx, |view, cx| view.is_finding(cx)));
}

#[gpui::test]
fn the_list_folds_again_after_a_wide_window_unless_it_is_searched(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    click_on("icon-button:Show files", cx);
    resize(BESIDE, cx);
    assert!(shows_list(cx));
    assert!(cx.debug_bounds("icon-button:Hide files").is_none());
    resize(FOLDED, cx);
    assert!(!shows_list(cx));

    resize(BESIDE, cx);
    press(&secondary("p"), cx);
    resize(FOLDED, cx);
    assert!(shows_list(cx));
    cx.simulate_input("boat");
    assert!(view.read_with(cx, |view, cx| view.is_finding(cx)));
}

#[gpui::test]
fn the_comments_take_the_place_of_the_open_list(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    press(&secondary("p"), cx);
    cx.simulate_input("boat");
    click_on("button:Comments 0", cx);
    assert!(!shows_list(cx));
    assert!(view.read_with(cx, |view, _| view.comment_list.is_open()));
}

#[gpui::test]
fn closing_the_list_keeps_the_comment_being_written(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    draft(cx);
    let name = view.read_with(cx, |view, _| view.files[1].file.change.name());
    let ways: [&dyn Fn(&mut VisualTestContext); 4] = [
        &|cx| press("escape", cx),
        &|cx| click_on("beside-files", cx),
        &|cx| click_on("icon-button:Hide files", cx),
        &|cx| {
            press(&secondary("p"), cx);
            cx.simulate_input(&name);
            press("enter", cx);
        },
    ];
    for close in ways {
        click_on("icon-button:Show files", cx);
        close(cx);
        assert!(!shows_list(cx));
        assert_eq!(text(&view, cx).as_deref(), Some("Which one is this?"));
    }
    // The key that starts a comment goes back to the one that's started.
    press("c", cx);
    cx.simulate_input(" Say so");
    assert_eq!(
        text(&view, cx).as_deref(),
        Some("Which one is this? Say so")
    );
}

#[gpui::test]
fn going_back_to_a_comment_closes_the_list_over_it(cx: &mut TestAppContext) {
    let (view, cx) = small_page(cx);
    draft(cx);
    click_on("icon-button:Show files", cx);
    press("c", cx);
    assert!(!shows_list(cx));
    cx.simulate_input(" Say so");
    assert_eq!(
        text(&view, cx).as_deref(),
        Some("Which one is this? Say so")
    );
}
