use std::sync::Arc;

use gpui::{AppContext as _, TestAppContext, VisualTestContext, size};
use model::{
    Source,
    fixtures::{FakeGit, RefusedWrite, TARKKA_ROOT, reading, trusting},
};

use super::*;
use crate::{
    reading::{
        lines::{NoLines, RowKind},
        tests::settle,
    },
    test_support::{click, init, px},
};

fn page(
    git: Arc<FakeGit>,
    cx: &mut TestAppContext,
) -> (Entity<ReadingView>, &mut VisualTestContext) {
    init(cx);
    let (view, cx) = cx.add_window_view(|_, cx| {
        let (full, repository) = reading::everyday_pull_request(&git, cx);
        let projects = cx.new(|_| trusting(git));
        ReadingView::pull_request(full, &repository, TARKKA_ROOT.into(), projects, cx)
    });
    cx.simulate_resize(size(px(1200.), px(900.)));
    settle(cx);
    (view, cx)
}

/// How many threads are on the page, each under the last line it's on.
fn placed(view: &ReadingView) -> usize {
    let rows = view.lines.rows.iter().enumerate();
    let threads = rows.filter_map(|(at, row)| match row.kind {
        RowKind::Comment(id) => Some((at, view.comments.get(id)?)),
        _ => None,
    });
    let mut placed = 0;
    for (at, comment) in threads {
        let above = view.lines.rows[..at]
            .iter()
            .rev()
            .find_map(|row| row.line());
        assert_eq!(above, comment.lines().map(|(_, last)| last));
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
fn a_pull_request_that_couldn_t_be_downloaded_reads_when_tried_again(cx: &mut TestAppContext) {
    let git = Arc::new(FakeGit::default());
    git.refuse_writes(Some(RefusedWrite::PullRequest));
    let (view, cx) = page(git.clone(), cx);
    view.read_with(cx, |view, _| {
        assert!(matches!(view.loading, Loading::Failed(_)));
    });
    git.refuse_writes(None);
    let again = cx.debug_bounds("button:Try again").unwrap();
    click(cx, again.center());
    settle(cx);
    view.read_with(cx, |view, _| {
        assert_eq!(view.files.len(), 18);
        assert!(placed(view) > 0);
    });
}
