//! A pull request that's open in the project's window, beside the rail.

use std::sync::Arc;

use gpui::{AnyView, App, AppContext, Context, Task, Window};
use mock::Mock;
use model::{
    PullRequestList,
    fixtures::{self, FakeGit, TARKKA, pull_requests},
};

use super::framed_on;
use crate::{
    mock_window,
    pull_requests::Finder,
    reading::{ReadingView, mocks::everyday_from},
};

pub(super) fn mocks() -> Vec<Mock> {
    vec![
        mock_window::mock("open_pull_request", "overview", |window, cx| {
            opened(|_, _, _| {}, window, cx)
        }),
        mock_window::mock("open_pull_request", "file", |window, cx| {
            opened(ReadingView::show_file, window, cx)
        }),
        // As much room as a window 1200 px wide has at 200%, too little for the list of files.
        mock_window::mock("open_pull_request", "files_over_page", |window, cx| {
            opened(ReadingView::open_list, window, cx)
        })
        .size(600., 480.),
    ]
}

fn opened(
    then: fn(&mut ReadingView, &mut Window, &mut Context<ReadingView>),
    window: &mut Window,
    cx: &mut App,
) -> AnyView {
    let git = Arc::new(FakeGit::default());
    let mut projects = fixtures::trusting(git.clone());
    projects.as_of = Some(fixtures::as_of());
    framed_on(
        projects,
        TARKKA,
        |view, window, cx| {
            let list = PullRequestList::read_whole(pull_requests::busy(), fixtures::as_of());
            let list = cx.new(|_| list);
            let finder = cx.new(|cx| Finder::new(list, None, cx));
            view.set_pull_requests(finder, cx);
            let projects = view.worktree.projects.clone();
            let answer = |full, _: &mut App| Task::ready(Ok(full));
            let page = cx.new(|cx| everyday_from(&git, answer, projects, cx));
            page.update(cx, |page, cx| then(page, window, cx));
            view.show_pull_request(page, window, cx);
        },
        window,
        cx,
    )
}
