use gpui::TestAppContext;
use model::fixtures::{FailingRead, FakeGit, FakePty};

use crate::driver::{App, Area, Key, Window};

/// The landing screen on a computer without Git, where terminals run the sample shell.
fn without_git(cx: &mut TestAppContext) -> (App, Window) {
    without_git_on(FakePty::default(), cx)
}

fn without_git_on(shells: FakePty, cx: &mut TestAppContext) -> (App, Window) {
    let mut app = App::on_git(FakeGit::failing(FailingRead::NoGit), cx).with_shell_on(shells);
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

/// An installer has more to do after it puts Git where Tarkka finds it.
#[gpui::test]
fn a_fix_runs_to_its_end_when_git_is_found_first(cx: &mut TestAppContext) {
    let looks: [fn(&mut App, &mut Window); 2] = [
        |_, window| window.click("icon-button:Try again"),
        |app, _| app.open_landing().activate(),
    ];
    let ends: [fn(&mut Window); 2] = [
        |window| window.press(Key::Interrupt),
        |window| window.click("icon-button:Close"),
    ];
    for (look, end) in looks.into_iter().zip(ends) {
        let (mut app, mut window) = without_git_on(FakePty::until_interrupted(), cx);
        window.click("button:Run in terminal");
        app.outside_tarkka(|git| git.fail(None));
        look(&mut app, &mut window);
        assert!(window.shows("git-wanted"));
        assert_eq!(app.shells_running(), 1, "the install was cut short");

        window.activate();
        end(&mut window);
        assert!(!window.shows("git-wanted"));
        assert!(window.focus_is_in(Area::Palette));
    }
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
