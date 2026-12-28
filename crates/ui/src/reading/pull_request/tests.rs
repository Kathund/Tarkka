use std::{cell::Cell, rc::Rc, sync::Arc};

use futures::channel::oneshot;
use gpui::{
    AppContext as _, Pixels, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext, point,
    size,
};
use markdown::Document;
use model::{
    CheckState, ForgeProblem, PullRequest, ReviewPlace, Source,
    fixtures::{FakeForge, FakeGit, RefusedWrite, TARKKA_ROOT, reading, trusting},
};

use super::*;
use crate::{
    reading::{
        lines::{NoLines, RowKind},
        tests::settle,
    },
    slow_load::SLOW,
    test_support::{click, init, px, run_frames, secondary},
};

fn page(
    git: Arc<FakeGit>,
    cx: &mut TestAppContext,
) -> (Entity<ReadingView>, &mut VisualTestContext) {
    page_with(git, |_| {}, cx)
}

/// The page of a pull request `with` something about it changed.
fn page_with(
    git: Arc<FakeGit>,
    with: fn(&mut PullRequest),
    cx: &mut TestAppContext,
) -> (Entity<ReadingView>, &mut VisualTestContext) {
    let (view, cx) = opening(git, with, |_, _, _, _| {}, cx);
    settle(cx);
    (view, cx)
}

/// One that just started to open, once `set_up` changed how its forge answers and what the list
/// knows of it.
fn opening(
    git: Arc<FakeGit>,
    with: fn(&mut PullRequest),
    set_up: impl FnOnce(&mut PullRequestSummary, &Arc<FakeForge>, &Entity<LivePullRequest>, &mut App),
    cx: &mut TestAppContext,
) -> (Entity<ReadingView>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (mut pull, forge, on_forge) = reading::everyday_on_forge(&git, with, cx);
        set_up(&mut pull, &forge, &on_forge, cx);
        let projects = cx.new(|_| trusting(git));
        let sign_in = cx.new(|_| SignIn::unanswered());
        let worktree = TARKKA_ROOT.into();
        ReadingView::pull_request(pull, on_forge, worktree, projects, sign_in, cx)
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    (view, cx)
}

/// How many threads are on the page, each under the last line it's on or its file's name.
fn placed(view: &ReadingView) -> usize {
    let rows = view.lines.rows.iter().enumerate();
    let threads = rows.filter_map(|(at, row)| match row.kind {
        RowKind::Comment(id) => Some((at, view.comments.get(id)?)),
        _ => None,
    });
    let mut placed = 0;
    for (at, comment) in threads {
        let above = &view.lines.rows[at - 1];
        match comment.is_on_file() {
            true => assert_eq!(above.kind, RowKind::Header),
            false => assert_eq!(above.line(), comment.lines().map(|(_, last)| last)),
        }
        placed += 1;
    }
    placed
}

#[gpui::test]
fn a_pull_request_reads_its_files_and_puts_its_threads_on_their_lines(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    view.read_with(cx, |view, _| {
        assert!(matches!(view.source(), Some(Source::Between { .. })));
        assert_eq!(view.files.len(), 18);
        assert_eq!(placed(view), view.comments.unresolved().count());
        assert!(placed(view) > 0);
        let moved = view
            .files
            .iter()
            .find(|file| file.file.change.renamed_from.is_some());
        assert_eq!(moved.unwrap().body.no_lines(), Some(NoLines::Moved));
    });
}

#[gpui::test]
fn a_number_in_a_comment_leads_to_that_one_on_the_forge(cx: &mut TestAppContext) {
    let mentions = |full: &mut PullRequest| {
        full.threads.truncate(1);
        full.threads[0].comments[0].text = "Like #12.".into();
    };
    let (view, cx) = page_with(Arc::new(FakeGit::default()), mentions, cx);
    let linked = "Like [#12](https://github.com/ferry/ferry/issues/12).";
    view.read_with(cx, |view, _| {
        let comment = view.comments.unresolved().next().unwrap();
        assert_eq!(*comment.written[0].document, Document::comment(linked));
    });
}

#[gpui::test]
fn a_pull_request_that_couldn_t_be_downloaded_reads_when_tried_again(cx: &mut TestAppContext) {
    let git = Arc::new(FakeGit::default());
    git.refuse_writes(Some(RefusedWrite::PullRequest));
    let (view, cx) = page(git.clone(), cx);
    view.read_with(cx, |view, _| {
        assert!(matches!(view.loading, Loading::Failed(_)));
    });
    git.refuse_writes(None);
    let again = cx.debug_bounds("icon-button:Try again").unwrap();
    click(cx, again.center());
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.files.len(), 18);
        assert!(placed(view) > 0);
    });
}

#[gpui::test]
fn the_files_wait_for_the_forge_under_what_the_list_knows(cx: &mut TestAppContext) {
    let slow = |_: &mut _, _: &_, pull: &Entity<LivePullRequest>, cx: &mut App| {
        let held = pull.update(cx, |pull, cx| pull.hold(cx));
        let wait = cx.background_executor().timer(SLOW * 4);
        let answers = cx.background_spawn(async move {
            wait.await;
            drop(held);
        });
        answers.detach();
    };
    let (view, cx) = opening(Arc::new(FakeGit::default()), |_| {}, slow, cx);
    run_frames(cx, SLOW / 2);
    assert!(cx.debug_bounds("open-on-forge").is_some());
    assert!(cx.debug_bounds("opening").is_none());
    run_frames(cx, SLOW);
    assert!(cx.debug_bounds("opening").is_some());
    assert!(view.read_with(cx, |view, _| view.files.is_empty()));
    run_frames(cx, SLOW * 4);
    assert!(cx.debug_bounds("opening").is_none());
    view.read_with(cx, |view, _| {
        assert_eq!(view.files.len(), 18);
        assert!(placed(view) > 0);
    });
}

#[gpui::test]
fn a_forge_that_couldn_t_be_reached_is_asked_again(cx: &mut TestAppContext) {
    let (view, cx) = out_of_reach(cx);
    assert!(view.read_with(cx, |view, _| view.files.is_empty()));
    let again = cx.debug_bounds("icon-button:Try again").unwrap();
    click(cx, again.center());
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.files.len(), 18);
        assert!(placed(view) > 0);
    });
}

/// One whose forge couldn't be reached, but can be by now.
fn out_of_reach(cx: &mut TestAppContext) -> (Entity<ReadingView>, &mut VisualTestContext) {
    let mut unreachable = None;
    let offline = |_: &mut _, forge: &Arc<FakeForge>, _: &_, _: &mut _| {
        forge.fail(Some(ForgeProblem::Offline));
        unreachable = Some(forge.clone());
    };
    let (view, cx) = opening(Arc::new(FakeGit::default()), |_| {}, offline, cx);
    settle(cx);
    unreachable.unwrap().fail(None);
    (view, cx)
}

/// Keeps the forge from answering what it's asked from now on until what this gives is dropped.
fn hold(view: &Entity<ReadingView>, cx: &mut VisualTestContext) -> oneshot::Sender<()> {
    view.update(cx, |view, cx| {
        let forge = &view.reader.as_ref().unwrap().forge;
        forge.update(cx, |forge, cx| forge.hold(cx))
    })
}

#[gpui::test]
fn coming_back_leaves_why_it_failed_until_the_forge_answers(cx: &mut TestAppContext) {
    let (view, cx) = out_of_reach(cx);
    // Asking again would wait for the second one too.
    let [first, _second] = [(); 2].map(|()| {
        let held = hold(&view, cx);
        view.update(cx, |view, cx| {
            view.read_if_unread(SystemTime::UNIX_EPOCH, cx)
        });
        run_frames(cx, SLOW * 3 / 2);
        assert!(cx.debug_bounds("icon-button:Try again").is_some());
        held
    });
    drop(first);
    run_frames(cx, SLOW);
    assert!(cx.debug_bounds("icon-button:Try again").is_none());
    assert_eq!(view.read_with(cx, |view, _| view.files.len()), 18);
}

#[gpui::test]
fn a_sign_in_that_ends_takes_why_it_failed_away(cx: &mut TestAppContext) {
    let (view, cx) = out_of_reach(cx);
    let _slow = hold(&view, cx);
    view.update(cx, |view, cx| {
        let sign_in = view.reader.as_ref().unwrap().sign_in.clone();
        sign_in.update(cx, |_, cx| cx.emit(StepEnded));
    });
    run_frames(cx, SLOW * 3 / 2);
    assert!(cx.debug_bounds("icon-button:Try again").is_none());
    assert!(cx.debug_bounds("opening").is_some());
}

/// The fake has nothing for the commit the list knew.
#[gpui::test]
fn commits_pushed_since_the_list_was_read_are_the_ones_on_the_page(cx: &mut TestAppContext) {
    let older = |pull: &mut PullRequestSummary, _: &_, _: &_, _: &mut _| {
        pull.head_commit = "0".repeat(40);
    };
    let (view, cx) = opening(Arc::new(FakeGit::default()), |_| {}, older, cx);
    settle(cx);
    view.read_with(cx, |view, _| assert_eq!(view.files.len(), 18));
}

fn scroll(view: &Entity<ReadingView>, by: f32, cx: &mut VisualTestContext) {
    let page = view.read_with(cx, |view, _| view.bounds.get().unwrap());
    cx.simulate_event(ScrollEvent {
        position: page.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(-by))),
        ..Default::default()
    });
    settle(cx);
}

fn press(cx: &mut VisualTestContext, keys: &str) {
    cx.simulate_keystrokes(keys);
    settle(cx);
}

/// The file being read, or `None` on the overview.
fn reading(view: &Entity<ReadingView>, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |view, _| view.current_file())
}

fn scrolled(view: &Entity<ReadingView>, cx: &mut VisualTestContext) -> Pixels {
    view.read_with(cx, |view, _| view.scroll_top())
}

#[gpui::test]
fn a_step_from_the_overview_goes_to_the_first_change_and_back_goes_to_the_top(
    cx: &mut TestAppContext,
) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    view.update_in(cx, |view, window, cx| window.focus(&view.focus_handle, cx));
    assert_eq!(reading(&view, cx), None);
    press(cx, "space");
    assert_eq!(reading(&view, cx), Some(0));
    assert_eq!(view.read_with(cx, |view, _| view.current), 0);
    assert!(scrolled(&view, cx) > Pixels::ZERO);
    press(cx, "shift-space");
    assert_eq!(reading(&view, cx), None);
    assert_eq!(scrolled(&view, cx), Pixels::ZERO);
}

#[gpui::test]
fn scrolling_goes_on_from_the_overview_to_the_files_and_back(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    let overview = view.read_with(cx, |view, _| view.overview_height().unwrap());
    scroll(&view, f32::from(overview) / 2., cx);
    assert_eq!(reading(&view, cx), None);
    scroll(&view, f32::from(overview) / 2., cx);
    assert_eq!(reading(&view, cx), Some(0));
    scroll(&view, -f32::from(overview), cx);
    assert_eq!(reading(&view, cx), None);
}

#[gpui::test]
fn closing_the_comments_goes_back_to_where_the_overview_was(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    view.update_in(cx, |view, window, cx| window.focus(&view.focus_handle, cx));
    scroll(&view, 40., cx);
    let there = scrolled(&view, cx);
    let comments = cx.debug_bounds("button:Comments 9").unwrap();
    click(cx, comments.center());
    press(cx, "space");
    assert!(reading(&view, cx).is_some());
    press(cx, "escape");
    assert_eq!(reading(&view, cx), None);
    assert_eq!(scrolled(&view, cx), there);
}

#[gpui::test]
fn the_overview_stays_put_when_its_text_wraps_differently(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    let height = view.read_with(cx, |view, _| view.overview_height());
    cx.simulate_resize(size(px(640.), px(900.)));
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.overview_height()) > height);
    assert_eq!(scrolled(&view, cx), Pixels::ZERO);
}

#[gpui::test]
fn only_a_failed_check_lists_the_checks_by_itself(cx: &mut TestAppContext) {
    let fail_one = |full: &mut PullRequest| full.checks[3].state = CheckState::Failed;
    let (_, cx) = page_with(Arc::new(FakeGit::default()), fail_one, cx);
    assert!(cx.debug_bounds("passed-checks").is_some());

    let run_one = |full: &mut PullRequest| full.checks[3].state = CheckState::Running;
    let (_, cx) = page_with(Arc::new(FakeGit::default()), run_one, cx);
    assert!(cx.debug_bounds("passed-checks").is_none());
    let checks = cx.debug_bounds("checks").unwrap();
    click(cx, checks.center());
    settle(cx);
    assert!(cx.debug_bounds("passed-checks").is_some());
}

#[gpui::test]
fn listing_the_checks_moves_the_files_down_and_folding_them_moves_them_back(
    cx: &mut TestAppContext,
) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    let mut turned = || {
        let checks = cx.debug_bounds("checks").unwrap();
        click(cx, checks.center());
        settle(cx);
        view.read_with(cx, |view, _| view.overview_height().unwrap())
    };
    let listed = turned();
    let folded = turned();
    assert!(listed > folded);
    assert_eq!(turned(), listed);
}

fn unreviewed(full: &mut PullRequest) {
    full.pull.reviews.clear();
    full.threads.clear();
}

#[gpui::test]
fn newest_goes_to_the_end_of_a_conversation_too_long_for_the_page(cx: &mut TestAppContext) {
    let (_, cx) = page(Arc::new(FakeGit::default()), cx);
    assert!(cx.debug_bounds("button:Newest").is_none());

    let talk = |full: &mut PullRequest| {
        unreviewed(full);
        let more = (0..20).map(|age| reading::remark("wanda", None, age, "Still waiting."));
        full.remarks.extend(more);
    };
    let (view, cx) = page_with(Arc::new(FakeGit::default()), talk, cx);
    let newest = cx.debug_bounds("button:Newest").unwrap();
    click(cx, newest.center());
    settle(cx);
    let page = view.read_with(cx, |view, _| view.bounds.get().unwrap());
    let last = cx.debug_bounds("remark").unwrap();
    assert!(last.bottom() < page.bottom() && last.top() > page.center().y);
    assert_eq!(reading(&view, cx), None);
}

#[gpui::test]
fn a_bot_s_remark_opens_and_folds_when_it_s_clicked(cx: &mut TestAppContext) {
    let only_a_bot = |full: &mut PullRequest| {
        unreviewed(full);
        let text = "Coverage went up.\n\nBy a lot.\n\nIn every file.";
        full.remarks = vec![reading::remark("coverage-bot", None, 5, text)];
    };
    let (view, cx) = page_with(Arc::new(FakeGit::default()), only_a_bot, cx);
    let mut heights = || {
        let card = cx.debug_bounds("remark").unwrap();
        let overview = view.read_with(cx, |view, _| view.overview_height().unwrap());
        click(cx, card.center());
        settle(cx);
        (card.size.height, overview)
    };
    let (folded, open, again) = (heights(), heights(), heights());
    assert!(open.0 > folded.0 && open.1 > folded.1);
    assert_eq!(again, folded);
}

#[gpui::test]
fn other_comments_show_under_the_reviews_once_their_line_is_clicked(cx: &mut TestAppContext) {
    // So the line is on screen.
    let fewer = |full: &mut PullRequest| full.threads.clear();
    let (view, cx) = page_with(Arc::new(FakeGit::default()), fewer, cx);
    let mut turned = || {
        let fold = cx.debug_bounds("thread-fold").unwrap();
        click(cx, fold.center());
        settle(cx);
        let shown = cx.debug_bounds("remark").is_some();
        let height = view.read_with(cx, |view, _| view.overview_height().unwrap());
        (shown, height)
    };
    let (open, folded) = (turned(), turned());
    assert!(open.0 && !folded.0);
    assert!(open.1 > folded.1);
    assert_eq!(turned(), open);
}

/// Clicks the only line comment on the overview.
fn click_line_comment(
    with: fn(&mut PullRequest),
    cx: &mut TestAppContext,
) -> (Entity<ReadingView>, &mut VisualTestContext) {
    let (view, cx) = page_with(Arc::new(FakeGit::default()), with, cx);
    let row = cx.debug_bounds("thread-row").unwrap();
    click(cx, row.center());
    settle(cx);
    (view, cx)
}

#[gpui::test]
fn a_line_comment_opens_on_its_line_in_the_code(cx: &mut TestAppContext) {
    let (view, cx) = click_line_comment(|full| full.threads.truncate(1), cx);
    let page = view.read_with(cx, |view, _| {
        let comment = view.comments.unresolved().next().unwrap();
        let picked = view.pick.map(|pick| (pick.from, pick.to));
        assert_eq!(picked, comment.lines());
        assert_eq!(view.current_file(), comment.file);
        assert!(comment.state.is_open());
        assert!(!view.comment_list.is_open());
        view.bounds.get().unwrap()
    });
    let card = cx.debug_bounds("comment-card").unwrap();
    assert!(page.contains(&card.origin));
}

#[gpui::test]
fn a_line_comment_on_old_code_opens_in_the_list_which_goes_back_to_the_overview(
    cx: &mut TestAppContext,
) {
    let outdated = |full: &mut PullRequest| {
        full.threads.truncate(1);
        full.threads[0].place = ReviewPlace::Outdated("-let id = 1;".into());
    };
    let (view, cx) = click_line_comment(outdated, cx);
    view.read_with(cx, |view, _| {
        let comment = view.comments.unresolved().next().unwrap();
        assert_eq!(view.comment_list.chosen(), Some(comment.id));
        assert!(view.comment_list.is_open());
    });
    press(cx, "escape");
    press(cx, "escape");
    view.read_with(cx, |view, _| {
        assert!(!view.comment_list.is_open() && view.reads_overview());
    });
}

#[gpui::test]
fn choosing_a_comment_on_a_whole_file_goes_to_the_file(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    view.update_in(cx, |view, window, cx| window.focus(&view.focus_handle, cx));
    let comments = cx.debug_bounds("button:Comments 9").unwrap();
    click(cx, comments.center());
    let mut on_file = None;
    for _ in 0..9 {
        press(cx, "space");
        on_file = view.read_with(cx, |view, _| {
            let comment = view.comments.get(view.comment_list.chosen()?)?;
            comment.is_on_file().then_some(comment.file).flatten()
        });
        if on_file.is_some() {
            break;
        }
    }
    let file = on_file.expect("one of them is on a whole file");
    assert_eq!(reading(&view, cx), Some(file));
    let header = view.read_with(cx, |view, _| view.geometry.top(view.lines.header(file)));
    assert_eq!(scrolled(&view, cx), header);
}

#[gpui::test]
fn escape_closes_whatever_is_open_before_it_leaves_the_page(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    let left = Rc::new(Cell::new(0));
    let noted = left.clone();
    cx.update(|window, cx| {
        let note = move |_, event: &ReadingEvent, _: &mut App| {
            let more = usize::from(matches!(event, ReadingEvent::Left));
            noted.set(noted.get() + more);
        };
        cx.subscribe(&view, note).detach();
        view.update(cx, |view, cx| {
            view.came_from("All open".into(), cx);
            window.focus(&view.focus_handle, cx);
        });
    });
    let comments = cx.debug_bounds("button:Comments 9").unwrap();
    click(cx, comments.center());
    press(cx, "space");
    press(cx, "?");
    press(cx, "secondary-p");
    cx.simulate_input("boat");
    for open in ["the keys", "the search", "the comments"] {
        press(cx, "escape");
        assert_eq!(left.get(), 0, "it left instead of closing {open}");
    }
    press(cx, "escape");
    assert_eq!(left.get(), 1);
}

#[gpui::test]
fn a_comment_is_copied_for_an_agent_where_nothing_sends_it(cx: &mut TestAppContext) {
    let (view, cx) = page(Arc::new(FakeGit::default()), cx);
    view.update_in(cx, |view, window, cx| window.focus(&view.focus_handle, cx));
    press(cx, "space c");
    cx.simulate_input("Say which berth this is");
    press(cx, &secondary("enter"));
    let list = cx.debug_bounds("button:Comments 10").unwrap();
    click(cx, list.center());
    assert!(cx.debug_bounds("button:Send 1 to #418").is_none());
    let copy = cx.debug_bounds("button:Copy 1 as prompt").unwrap();
    click(cx, copy.center());
    let copied = cx.read_from_clipboard().and_then(|it| it.text()).unwrap();
    assert!(copied.contains("Say which berth this is"), "{copied}");
}
