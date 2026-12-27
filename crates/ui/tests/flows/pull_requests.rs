use std::sync::Arc;

use gpui::TestAppContext;
use model::{
    ForgeProblem,
    fixtures::{FakeForge, TARKKA, pull_requests::busy},
};

use crate::driver::App;

#[gpui::test]
fn without_a_forge_pull_requests_answers_with_a_notice(cx: &mut TestAppContext) {
    let mut window = App::new(cx).open(TARKKA);
    window.activate();
    window.click("rail:Pull requests");
    assert!(window.shows("notice-tooltip:This panel isn't wired up yet"));
    assert!(window.shows("row:README.md"), "the Files panel went away");
}

#[gpui::test]
fn another_worktree_shows_the_list_the_last_one_read(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    let mut window = App::new(cx).with_forge(forge.clone()).open(TARKKA);
    window.activate();
    window.click("rail:Pull requests");
    let newest = busy().open.into_iter().max_by_key(|pull| pull.updated);
    let newest = format!("pull:{}", newest.expect("some are open").number);
    assert!(window.shows(&newest));

    forge.fail(Some(ForgeProblem::Offline));
    window.pick_in_palette("worktree:fuzzy-ranking");
    assert!(window.shows(&newest));
}

#[gpui::test]
fn a_saved_filter_shows_in_another_worktree(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    let mut window = App::new(cx).with_forge(forge).open(TARKKA);
    window.activate();
    window.click("rail:Pull requests");
    window.click("filter:Folder");
    window.click("menu-item:berths");
    window.click("button:Save as filter");
    window.pick_in_palette("worktree:fuzzy-ranking");
    assert!(window.shows("row:berths"));
}
