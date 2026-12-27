use std::{
    sync::Arc,
    time::{Duration, SystemTime},
};

use gpui::TestAppContext;
use model::{
    ForgeCli, ForgeProblem, TokenSource,
    fixtures::{FakeForge, TARKKA, TARKKA_ROOT, pull_requests::busy},
};

use crate::driver::{App, Area, Window};

fn shows_the_list(window: &mut Window) -> bool {
    let newest = busy().open.into_iter().max_by_key(|pull| pull.updated);
    window.shows(&format!("pull:{}", newest.expect("some are open").number))
}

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
    assert!(shows_the_list(&mut window));

    forge.fail(Some(ForgeProblem::Offline));
    window.pick_in_palette("worktree:fuzzy-ranking");
    assert!(shows_the_list(&mut window));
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

#[gpui::test]
fn signing_in_runs_in_a_terminal_and_the_list_loads_on_coming_back(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    let cli = ForgeCli::Installed;
    forge.fail(Some(ForgeProblem::NoToken { cli }));
    let mut app = App::new(cx).with_shell().with_forge(forge.clone());
    let mut window = app.open(TARKKA);
    window.activate();
    window.click("rail:Pull requests");
    window.click("button:Run in terminal");
    assert!(window.shows("row:README.md"), "Files isn't showing");
    assert!(window.shows("tab:gh auth login"));
    assert!(window.focus_is_in(Area::Terminal));
    let screens = app.terminal_screens(TARKKA_ROOT).concat();
    assert!(screens.contains("❯ gh auth login"), "{screens}");

    forge.fail(None);
    window.click("rail:Pull requests");
    assert!(shows_the_list(&mut window));
}

#[gpui::test]
fn each_problem_offers_only_what_can_solve_it(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    let mut app = App::new(cx).with_shell().with_forge(forge.clone());
    let mut window = app.open(TARKKA);
    window.activate();
    let gh_token = TokenSource::Variable("GH_TOKEN");
    let hidden = |token| ForgeProblem::Hidden {
        me: "vera".into(),
        token,
    };
    let missing = |install| ForgeProblem::NoToken {
        cli: ForgeCli::Missing { install },
    };
    let sign_in = Some("gh auth login");
    for (problem, command, again) in [
        (
            missing(Some("brew install gh")),
            Some("brew install gh"),
            false,
        ),
        (missing(None), None, false),
        (ForgeProblem::Refused { token: gh_token }, None, false),
        (
            ForgeProblem::Refused {
                token: TokenSource::Cli,
            },
            sign_in,
            false,
        ),
        (hidden(gh_token), None, true),
        (hidden(TokenSource::Cli), sign_in, true),
        (ForgeProblem::Offline, None, true),
    ] {
        forge.fail(Some(problem.clone()));
        window.click("rail:Files");
        window.click("rail:Pull requests");
        let runs = window.shows("button:Run in terminal");
        assert_eq!(runs, command.is_some(), "{problem:?}");
        if let Some(command) = command {
            assert!(window.shows(&format!("command:{command}")), "{problem:?}");
        }
        assert_eq!(window.shows("button:Try again"), again, "{problem:?}");
    }
}

#[gpui::test]
fn the_list_is_read_by_itself_once_a_limit_ends(cx: &mut TestAppContext) {
    let forge = Arc::new(FakeForge::default());
    // Waiting moves timers but not the clock, so the limit has ended by it already.
    let limited = ForgeProblem::RateLimited {
        until: SystemTime::UNIX_EPOCH,
        me: Some("vera".into()),
    };
    forge.fail(Some(limited));
    let mut window = App::new(cx).with_forge(forge.clone()).open(TARKKA);
    window.activate();
    window.click("rail:Pull requests");
    assert!(!window.shows("button:Try again"));
    forge.fail(None);
    window.wait(Duration::from_secs(59));
    assert!(!shows_the_list(&mut window), "it asked again too soon");
    window.wait(Duration::from_secs(1));
    assert!(shows_the_list(&mut window));
}
