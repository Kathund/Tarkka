use std::path::Path;

use gpui::TestAppContext;
use model::{
    GitBackend as _,
    fixtures::{HARBOR, HARBOR_ROOT, RefusedWrite, TARKKA, TARKKA_ROOT},
};

use crate::driver::{App, Key, Window};

const ROW: &str = "crates/components/src/palette/row.rs";
const SCOPE: &str = "crates/components/src/palette/scope.rs";
const LAYOUT: &str = "src/gui/layout.rs";

fn type_in(window: &mut Window, path: &str) {
    window.open_in_editor(path.rsplit('/').next().unwrap());
    window.click("content");
    window.type_text("TYPED");
}

/// Tarkka's window under `save`, the user's setting for saving, with each of `paths` typed in.
fn typed_in(save: &str, paths: &[&str], cx: &mut TestAppContext) -> (App, Window) {
    let mut app = App::new(cx);
    app.user_settings(&format!("editor.save = \"{save}\"\n"));
    let mut window = app.open_changes(TARKKA);
    for path in paths {
        type_in(&mut window, path);
    }
    (app, window)
}

fn saved(app: &App, root: &str, path: &str) -> bool {
    app.file(root, path).contains("TYPED")
}

#[gpui::test]
fn save_saves_every_file_and_quits(cx: &mut TestAppContext) {
    let (app, mut window) = typed_in("manual", &[ROW, SCOPE], cx);
    window.close();
    assert!(window.is_open(), "it closed before asking");
    assert!(!saved(&app, TARKKA_ROOT, ROW));
    window.click("button:Save both");
    assert!(!window.is_open());
    for path in [ROW, SCOPE] {
        assert!(saved(&app, TARKKA_ROOT, path), "{path} wasn't saved");
    }
}

#[gpui::test]
fn dont_save_quits_and_leaves_the_file_alone(cx: &mut TestAppContext) {
    let (app, mut window) = typed_in("manual", &[ROW], cx);
    window.close();
    window.click("button:Don't save");
    assert!(!window.is_open());
    assert!(!saved(&app, TARKKA_ROOT, ROW));
}

#[gpui::test]
fn cancel_keeps_the_window_and_the_edits(cx: &mut TestAppContext) {
    let (app, mut window) = typed_in("manual", &[ROW], cx);
    window.close();
    // Asking to close it again is no answer.
    window.close();
    assert!(window.shows("button:Don't save"));
    window.press(Key::Dismiss);
    assert!(window.is_open());
    assert!(!window.shows("button:Don't save"));
    assert!(!saved(&app, TARKKA_ROOT, ROW));
    window.close();
    window.click("button:Save");
    assert!(saved(&app, TARKKA_ROOT, ROW), "the edits went");
}

#[gpui::test]
fn under_auto_saving_it_saves_what_was_just_typed_and_quits(cx: &mut TestAppContext) {
    let (app, mut window) = typed_in("auto", &[ROW], cx);
    assert!(!saved(&app, TARKKA_ROOT, ROW), "it saved before closing");
    window.close();
    assert!(!window.is_open());
    assert!(saved(&app, TARKKA_ROOT, ROW));
}

#[gpui::test]
fn only_the_last_window_asks_and_about_every_project(cx: &mut TestAppContext) {
    let (mut app, mut tarkka) = typed_in("manual", &[ROW], cx);
    let mut harbor = app.open_changes(HARBOR);
    type_in(&mut harbor, LAYOUT);
    tarkka.close();
    assert!(!tarkka.is_open());
    harbor.close();
    assert!(harbor.is_open());
    harbor.click("button:Save both");
    assert!(!harbor.is_open());
    assert!(saved(&app, TARKKA_ROOT, ROW));
    assert!(saved(&app, HARBOR_ROOT, LAYOUT));
}

#[gpui::test]
fn dont_save_still_saves_a_project_under_auto_saving(cx: &mut TestAppContext) {
    let (mut app, mut tarkka) = typed_in("auto", &[], cx);
    app.project_settings(HARBOR, "editor.save = \"manual\"\n");
    let mut harbor = app.open_changes(HARBOR);
    type_in(&mut harbor, LAYOUT);
    harbor.close();
    type_in(&mut tarkka, ROW);
    tarkka.close();
    // The one file it asks about is harbor's.
    tarkka.click("button:Don't save");
    assert!(!tarkka.is_open());
    assert!(saved(&app, TARKKA_ROOT, ROW));
    assert!(!saved(&app, HARBOR_ROOT, LAYOUT));
}

#[gpui::test]
fn a_save_that_fails_asks_before_the_edits_are_lost(cx: &mut TestAppContext) {
    let ways: [fn(&mut App); 2] = [
        |app| {
            app.outside_tarkka(|git| {
                git.write_file(Path::new(TARKKA_ROOT), Path::new(ROW), b"elsewhere")
                    .unwrap()
            })
        },
        |app| app.outside_tarkka(|git| git.refuse_writes(Some(RefusedWrite::Save))),
    ];
    for save in ["manual", "auto"] {
        for fail_saves in ways {
            let (mut app, mut window) = typed_in(save, &[ROW], cx);
            fail_saves(&mut app);
            let try_to_quit = |window: &mut Window| {
                window.close();
                if save == "manual" {
                    window.click("button:Save");
                }
            };
            try_to_quit(&mut window);
            window.press(Key::Dismiss);
            assert!(window.is_open());
            try_to_quit(&mut window);
            window.click("button:Quit without saving");
            assert!(!window.is_open());
            assert!(!saved(&app, TARKKA_ROOT, ROW));
        }
    }
}

#[gpui::test]
fn quitting_with_no_window_closed_saves_only_under_auto_saving(cx: &mut TestAppContext) {
    let (mut app, _window) = typed_in("auto", &[ROW], cx);
    app.quit_from_outside();
    assert!(saved(&app, TARKKA_ROOT, ROW));

    let (mut app, _window) = typed_in("manual", &[ROW], cx);
    app.quit_from_outside();
    assert!(!saved(&app, TARKKA_ROOT, ROW));
}
