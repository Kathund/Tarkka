use std::{path::PathBuf, sync::Arc};

use gpui::{AppContext as _, TestAppContext};

use super::*;
use crate::{
    DocumentSide,
    fixtures::{FakeGit, TARKKA_ROOT, reading, trusting},
};

/// Its old version is at the path it moved from, which only the comparison has.
#[gpui::test]
async fn a_file_a_pull_request_moved_keeps_its_old_version_when_read_again(
    cx: &mut TestAppContext,
) {
    let git = Arc::new(FakeGit::default());
    let (full, repository) = cx.update(|cx| reading::everyday_pull_request(&git, cx));
    let commits = PullRequestCommits::new(&repository, &full.pull);
    let projects = cx.new(|_| trusting(git));
    let root = Path::new(TARKKA_ROOT);
    let compared = projects.update(cx, |projects, cx| projects.compare(root, commits, cx));
    let source = compared.await.unwrap().source;
    let moved = PathBuf::from("crates/ferry/src/trains/feed.rs");
    let mut opened = projects.update(cx, |projects, cx| {
        projects.open_files(root, &source, [moved], cx)
    });
    let opened = opened.remove(0).await;
    let document = opened.document().unwrap();
    let has_old = |cx: &mut TestAppContext| {
        document.read_with(cx, |it, _| it.source_snapshot(DocumentSide::Base).present)
    };
    assert!(has_old(cx));
    let read_again = projects.update(cx, |projects, cx| {
        projects.refresh_documents(root, |_| true, cx)
    });
    read_again.await;
    assert!(has_old(cx));
}
