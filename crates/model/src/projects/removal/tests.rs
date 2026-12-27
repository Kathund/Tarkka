use gpui::{AppContext as _, Entity, TestAppContext};

use super::*;
use crate::{
    FileKey, GridSize, Notices, RunConfig, RunKind, Runs, Source, Terminals, Trust,
    fixtures::{self, FakeGit, FakePty, HARBOR},
};

const ROOT: &str = "~/code/harbor";
/// On `fix/tooltip-clip`, which has no commit the base lacks.
const MERGED: &str = "~/code/harbor-wt/tooltip-clip";
const SEARCH: &str = "~/code/harbor-wt/settings-search";

fn harbor(git: FakeGit, cx: &mut TestAppContext) -> Entity<Projects> {
    cx.new(|_| fixtures::trusting(Arc::new(git)))
}

/// Adds an untracked file to the sample worktree at `worktree`.
fn create_file(git: &FakeGit, worktree: &str) -> PathBuf {
    let file = PathBuf::from("notes.md");
    git.create_file(Path::new(worktree), &file).unwrap();
    file
}

fn remove(
    projects: &Entity<Projects>,
    folder: &str,
    loss: Loss,
    cx: &mut TestAppContext,
) -> Task<Result<()>> {
    projects.update(cx, |projects, cx| {
        projects.remove_worktree(HARBOR, Path::new(ROOT), folder.into(), loss, cx)
    })
}

/// Each toast's title, oldest first. Only failures toast: the list shows what a delete did.
fn toasts(cx: &mut TestAppContext) -> Vec<String> {
    let notices = cx.update(Notices::global);
    notices.read_with(cx, |notices, _| {
        let toasts = notices.toasts().iter();
        toasts.map(|(_, notice)| notice.title.to_string()).collect()
    })
}

fn worktrees(projects: &Entity<Projects>, cx: &mut TestAppContext) -> Vec<PathBuf> {
    projects.read_with(cx, |projects, _| {
        let worktrees = &projects.project(HARBOR).unwrap().repository.worktrees;
        worktrees.iter().map(|it| it.path.clone()).collect()
    })
}

fn branches(projects: &Entity<Projects>, cx: &mut TestAppContext) -> Vec<SharedString> {
    projects.read_with(cx, |projects, _| {
        let repository = &projects.project(HARBOR).unwrap().repository;
        repository
            .branches
            .iter()
            .map(|it| it.name.clone())
            .collect()
    })
}

#[gpui::test]
async fn uncommitted_files_keep_a_worktree_until_losing_them_is_accepted(cx: &mut TestAppContext) {
    let git = FakeGit::default();
    create_file(&git, MERGED);
    let projects = harbor(git, cx);

    remove(&projects, MERGED, Loss::Refuse, cx)
        .await
        .unwrap_err();
    assert_eq!(toasts(cx), ["Couldn't delete worktree"]);
    projects.read_with(cx, |projects, _| {
        let repository = &projects.project(HARBOR).unwrap().repository;
        assert!(repository.checked_out("fix/tooltip-clip").is_some());
    });

    remove(&projects, MERGED, Loss::Accept, cx).await.unwrap();
    assert!(!worktrees(&projects, cx).contains(&PathBuf::from(MERGED)));
    assert!(!branches(&projects, cx).contains(&"fix/tooltip-clip".into()));
}

/// Types in the file at `path` in the sample worktree at `worktree`, and saves nothing.
async fn type_in(projects: &Entity<Projects>, worktree: &str, path: &str, cx: &mut TestAppContext) {
    let key = FileKey {
        source: Source::Uncommitted,
        path: path.into(),
    };
    let opening = projects.update(cx, |projects, cx| {
        projects.open_document(worktree.into(), key, cx)
    });
    let opened = opening.await;
    let document = opened.document().expect("it's text");
    document.update(cx, |document, cx| document.edit(0..0, "typed", cx));
}

fn only_unsaved(projects: &Entity<Projects>, folder: &str, cx: &mut TestAppContext) -> usize {
    projects.read_with(cx, |projects, cx| {
        let repository = &projects.project(HARBOR).unwrap().repository;
        let mut worktrees = repository.worktrees.iter();
        let worktree = worktrees.find(|it| it.path == Path::new(folder)).unwrap();
        projects.only_unsaved(worktree, cx)
    })
}

#[gpui::test]
async fn a_file_both_uncommitted_and_unsaved_counts_once(cx: &mut TestAppContext) {
    let projects = harbor(FakeGit::with_leftovers(), cx);
    let read = projects.update(cx, |projects, cx| projects.read_changes(SEARCH.into(), cx));
    read.await.unwrap();
    type_in(&projects, SEARCH, "notes.md", cx).await;
    assert_eq!(only_unsaved(&projects, SEARCH, cx), 0);

    type_in(&projects, SEARCH, "README.md", cx).await;
    assert_eq!(only_unsaved(&projects, SEARCH, cx), 1);
}

/// Such as when they were committed in a terminal, with the changes last read before that.
#[gpui::test]
async fn unsaved_edits_count_when_the_changes_read_are_out_of_date(cx: &mut TestAppContext) {
    let git = Arc::new(FakeGit::default());
    let file = create_file(&git, MERGED);
    let projects = cx.new(|_| fixtures::trusting(git.clone()));
    let read = projects.update(cx, |projects, cx| projects.read_changes(MERGED.into(), cx));
    read.await.unwrap();
    type_in(&projects, MERGED, "notes.md", cx).await;

    let merged = Path::new(MERGED);
    git.set_staged(merged, Trust::Trusted, &[file], true)
        .unwrap();
    git.commit(merged, Trust::Trusted, "Add notes").unwrap();
    projects.update(cx, |projects, cx| projects.read_worktrees(HARBOR, cx));
    cx.run_until_parked();
    assert_eq!(only_unsaved(&projects, MERGED, cx), 1);
}

#[gpui::test]
async fn a_worktree_being_deleted_isnt_deleted_twice(cx: &mut TestAppContext) {
    let projects = harbor(FakeGit::default(), cx);
    let first = remove(&projects, MERGED, Loss::Refuse, cx);
    let second = remove(&projects, MERGED, Loss::Refuse, cx);
    let refused = second.await.unwrap_err().to_string();
    assert_eq!(refused, format!("Already deleting {MERGED}"));
    first.await.unwrap();
    // The refusal isn't news, and the delete that ran shows in the list.
    assert_eq!(toasts(cx), Vec::<String>::new());
}

#[gpui::test(iterations = 10)]
async fn staging_left_to_write_when_its_worktree_is_deleted_ends_with_it(cx: &mut TestAppContext) {
    let git = FakeGit::default();
    let file = create_file(&git, SEARCH);
    let projects = harbor(git, cx);
    let read = projects.update(cx, |projects, cx| projects.read_changes(SEARCH.into(), cx));
    read.await.unwrap();
    let removed = remove(&projects, SEARCH, Loss::Accept, cx);
    projects.update(cx, |projects, cx| {
        for staged in [true, false].repeat(6) {
            projects.set_staged(Path::new(SEARCH), &file, staged, cx);
        }
    });
    removed.await.unwrap();
    cx.run_until_parked();
    projects.read_with(cx, |projects, cx| {
        let left = projects.read_worktree(Path::new(SEARCH), cx);
        assert!(left.is_none_or(|it| it.unwritten == 0));
    });
}

#[gpui::test]
async fn an_unmerged_branch_goes_only_when_losing_its_commits_is_accepted(cx: &mut TestAppContext) {
    let projects = harbor(FakeGit::default(), cx);
    let branch: SharedString = "hotfix/1.8.2".into();
    let lacked = |cx: &mut TestAppContext| {
        projects.read_with(cx, |projects, _| {
            let unmerged = projects.unmerged(HARBOR).expect("read");
            unmerged.commits.get(&branch).copied()
        })
    };
    let delete = |loss, cx: &mut TestAppContext| {
        projects.update(cx, |projects, cx| {
            projects.delete_branch(HARBOR, Path::new(ROOT), branch.clone(), loss, cx)
        })
    };
    projects
        .update(cx, |projects, cx| projects.read_unmerged(HARBOR, cx))
        .await
        .unwrap();
    assert_eq!(lacked(cx), Some(3));

    delete(Loss::Refuse, cx).await.unwrap_err();
    assert!(branches(&projects, cx).contains(&branch));

    delete(Loss::Accept, cx).await.unwrap();
    assert!(!branches(&projects, cx).contains(&branch));
    assert_eq!(toasts(cx), ["Couldn't delete branch"]);
    cx.run_until_parked();
    assert_eq!(lacked(cx), None, "the count wasn't read again");
}

/// Starts a terminal, one whose tab then closes, and a run, in each of the sample worktrees at
/// `folders`.
fn start_processes(folders: &[&str], cx: &mut TestAppContext) -> Arc<FakePty> {
    let pty = Arc::new(FakePty::new(folders.iter().map(PathBuf::from).collect()));
    let app = RunConfig {
        name: "app".into(),
        command: "cargo run".into(),
        kind: RunKind::Project,
        script: None,
    };
    cx.update(|cx| {
        let terminals = cx.new(|_| Terminals::new(Some(pty.clone())));
        let runs = cx.new(|_| Runs::new(Some(pty.clone())));
        for folder in folders.iter().map(Path::new) {
            terminals.update(cx, |terminals, cx| {
                let size = GridSize { rows: 10, cols: 40 };
                terminals.open(folder, size, cx);
                let closed = terminals.open(folder, size, cx).expect("a shell runs here");
                terminals.close(&closed, cx);
            });
            runs.update(cx, |runs, cx| runs.run(folder, &app, None, cx));
        }
        Terminals::set_global(terminals, cx);
        Runs::set_global(runs, cx);
    });
    cx.run_until_parked();
    pty
}

#[gpui::test]
async fn a_deleted_worktree_ends_what_runs_in_it_and_nothing_else(cx: &mut TestAppContext) {
    let projects = harbor(FakeGit::default(), cx);
    let pty = start_processes(&[MERGED, SEARCH], cx);
    assert_eq!(pty.running(), 6);

    remove(&projects, MERGED, Loss::Refuse, cx).await.unwrap();
    cx.run_until_parked();
    assert_eq!(pty.running(), 3);
}

#[gpui::test]
async fn a_refused_delete_ends_nothing(cx: &mut TestAppContext) {
    let git = FakeGit::default();
    create_file(&git, MERGED);
    let projects = harbor(git, cx);
    let pty = start_processes(&[MERGED], cx);

    remove(&projects, MERGED, Loss::Refuse, cx)
        .await
        .unwrap_err();
    cx.run_until_parked();
    assert_eq!(pty.running(), 3);
}

#[gpui::test]
fn a_worktree_missing_from_a_read_ends_what_runs_in_it_only_once_its_deleted(
    cx: &mut TestAppContext,
) {
    let projects = harbor(FakeGit::default(), cx);
    cx.update(|cx| Projects::end_processes_with_worktrees(&projects, cx));
    let pty = start_processes(&[MERGED, SEARCH], cx);
    let miss = |folder: &str, cx: &mut TestAppContext| {
        projects.update(cx, |projects, cx| {
            projects.forget_worktree(HARBOR, Path::new(folder));
            cx.notify();
        });
        cx.run_until_parked();
    };

    miss(MERGED, cx);
    assert_eq!(pty.running(), 6, "a read missed it");

    pty.delete_worktree(Path::new(SEARCH));
    miss(SEARCH, cx);
    assert_eq!(pty.running(), 3, "it was deleted");
}
