use gpui::TestAppContext;
use model::fixtures::{FailingRead, FakeGit};

use crate::driver::{App, Area, Key, Window};

/// The landing screen on a computer without Git, where terminals run the sample shell.
fn without_git(cx: &mut TestAppContext) -> (App, Window) {
    let mut app = App::on_git(FakeGit::failing(FailingRead::NoGit), cx).with_shell();
    let mut window = app.open_landing();
    window.activate();
    assert!(window.shows("git-wanted"));
    assert!(!window.shows("palette"));
    (app, window)
}

#[gpui::test]
fn the_palette_returns_once_a_fix_has_installed_git(cx: &mut TestAppContext) {
    let (mut app, mut window) = without_git(cx);
    window.click("button:Run in terminal");
    assert!(window.focus_is_in(Area::Terminal), "it isn't Git yet");

    window.click("icon-button:Close");
    app.outside_tarkka(|git| git.fail(None));
    assert!(window.shows("git-wanted"), "it was looked for unasked");
    window.click("button:Run in terminal");
    assert!(!window.shows("git-wanted"));
    assert!(window.focus_is_in(Area::Palette));
}

#[gpui::test]
fn git_is_looked_for_when_the_window_is_back(cx: &mut TestAppContext) {
    let (mut app, mut window) = without_git(cx);
    window.deactivate();
    app.outside_tarkka(|git| git.fail(None));
    window.activate();
    assert!(!window.shows("git-wanted"));
    assert!(window.focus_is_in(Area::Palette));
}

/// Keys reach the window's shortcuts though the palette isn't there to have the focus.
#[gpui::test]
fn settings_open_from_the_card_and_close_back_to_it(cx: &mut TestAppContext) {
    let (_, mut window) = without_git(cx);
    window.press(Key::OpenSettings);
    assert!(!window.shows("git-wanted"));
    window.press(Key::Dismiss);
    assert!(window.shows("git-wanted"));
    window.press(Key::OpenSettings);
    assert!(!window.shows("git-wanted"));
}
