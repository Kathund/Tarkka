use std::time::Duration;

use super::*;
use crate::fixtures;

fn reviewed(verdicts: &[Verdict]) -> PullRequest {
    let mut pull = fixtures::pull_requests::busy().open.remove(0);
    pull.reviews = verdicts
        .iter()
        .map(|&verdict| Review {
            by: "tove".into(),
            verdict,
            at: pull.pushed,
        })
        .collect();
    pull
}

#[test]
fn requested_changes_outweigh_an_approval() {
    let pull = reviewed(&[Verdict::Approved, Verdict::ChangesRequested]);
    assert_eq!(pull.verdict(), Some(Verdict::ChangesRequested));
}

#[test]
fn an_approval_outweighs_a_comment() {
    let pull = reviewed(&[Verdict::Commented, Verdict::Approved]);
    assert_eq!(pull.verdict(), Some(Verdict::Approved));
    assert_eq!(reviewed(&[]).verdict(), None);
}

#[test]
fn only_commits_after_the_newest_review_count_as_new() {
    let mut pull = reviewed(&[Verdict::ChangesRequested]);
    assert!(!pull.pushed_since_review());
    pull.pushed += Duration::from_secs(1);
    assert!(pull.pushed_since_review());
    assert!(!reviewed(&[]).pushed_since_review());
}

fn part(me: &str, pulls: Vec<PullRequest>) -> PullRequestPart {
    PullRequestPart {
        me: me.to_string().into(),
        total: pulls.len(),
        pulls,
        next: None,
    }
}

fn numbers(pulls: &[PullRequest]) -> Vec<usize> {
    pulls.iter().map(|pull| pull.number).collect()
}

#[test]
fn the_first_part_again_brings_what_was_updated_while_the_rest_were_read() {
    let mut open = fixtures::pull_requests::small().open;
    let mut missed = open.pop().unwrap();
    let last = open.split_off(3);
    let mut moved = open[2].clone();
    let first = open[0].clone();
    let mut pulls = PullRequests::default();
    pulls.add(part("vera", open));
    pulls.add(part("vera", last));
    moved.updated = first.updated + Duration::from_secs(1);
    moved.title = "Keep the moths away too".into();
    missed.updated = first.updated + Duration::from_secs(2);
    pulls.add(part("vera", vec![missed, moved, first]));
    assert_eq!(numbers(&pulls.open), [19, 24, 27, 26, 21]);
    assert_eq!(pulls.get(24).unwrap().title, "Keep the moths away too");
}

#[test]
fn nearby_ones_share_a_file_with_the_branch_and_are_someone_elses() {
    let changing = |index: usize, author: &'static str, paths: &[&str]| {
        let mut pull = fixtures::pull_requests::small().open.remove(index);
        pull.author = author.into();
        pull.paths = paths.iter().map(PathBuf::from).collect();
        pull
    };
    let one = changing(0, "amal", &["a.rs", "b.rs"]);
    let elsewhere = changing(1, "amal", &["z.rs"]);
    let own = changing(2, "vera", &["b.rs", "c.rs"]);
    let two = changing(3, "noor", &["a.rs", "b.rs", "c.rs"]);
    let mut pulls = PullRequests::default();
    pulls.add(part("vera", vec![one.clone(), elsewhere, own]));
    pulls.set_branch_files(["b.rs", "c.rs"].map(PathBuf::from).into());
    pulls.add(part("vera", vec![two.clone()]));
    let nearby: Vec<_> = pulls.nearby().collect();
    assert_eq!(
        nearby,
        [(&two, Path::new("b.rs")), (&one, Path::new("b.rs"))]
    );
}
