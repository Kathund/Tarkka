use std::{path::Path, time::SystemTime};

use jiff::Timestamp;
use model::{
    ChangedPaths, Checks, ForgeId, ForgeProblem, Label, PullRequest, Review, TokenSource, Verdict,
};
use serde_json::{Value, json};

use super::*;
use crate::{
    api::Request,
    test_support::{api, ok},
};

/// A time on the `day`th of March.
fn day(day: u32) -> String {
    format!("2026-03-{day:02}T08:00:00Z")
}

fn at(date: &str) -> SystemTime {
    date.parse::<Timestamp>().unwrap().into()
}

fn person(login: &str) -> Value {
    json!({ "__typename": "User", "login": login })
}

/// The last page of a list, or the only one.
fn page(nodes: &[Value]) -> Value {
    json!({ "pageInfo": { "hasNextPage": false, "endCursor": null }, "nodes": nodes })
}

/// A page with another after it, which starts at `cursor`.
fn page_before(cursor: &str, nodes: &[Value]) -> Value {
    json!({ "pageInfo": { "hasNextPage": true, "endCursor": cursor }, "nodes": nodes })
}

/// `value` with the fields of `changes` in place of its own.
fn with(mut value: Value, changes: Value) -> Value {
    let Value::Object(changes) = changes else {
        panic!("only an object has fields");
    };
    value.as_object_mut().unwrap().extend(changes);
    value
}

/// A pull request last updated on the day of its number, as GitHub answers and as it should read.
fn quiet(number: usize) -> (Value, PullRequest) {
    let updated = day(number as u32);
    let answer = json!({
        "id": format!("pull-{number}"),
        "number": number,
        "url": format!("https://github.com/ferry/ferry/pull/{number}"),
        "title": "Ring the bell at noon",
        "author": null,
        "isDraft": true,
        "baseRefName": "main",
        "baseRefOid": "ba5e",
        "headRefName": "bell",
        "headRefOid": "bead",
        "additions": 3,
        "deletions": 1,
        "changedFiles": 1,
        "files": { "nodes": [{ "path": "src/bell.rs" }] },
        "labels": { "nodes": [] },
        "updatedAt": updated,
        "mergeable": "UNKNOWN",
        "viewerLatestReviewRequest": null,
        "latestReviews": { "nodes": [] },
        "latestOpinionatedReviews": { "nodes": [] },
        "stack": null,
        "commits": { "nodes": [
            { "commit": { "committedDate": day(1), "checkSuites": { "nodes": [] } } },
        ] },
        "statusCheckRollup": null,
    });
    let pull = PullRequest {
        id: ForgeId(format!("pull-{number}")),
        number,
        url: format!("https://github.com/ferry/ferry/pull/{number}"),
        title: "Ring the bell at noon".into(),
        author: "ghost".into(),
        draft: true,
        base: "main".into(),
        base_commit: "ba5e".into(),
        head: "bell".into(),
        head_commit: "bead".into(),
        head_ref: format!("refs/pull/{number}/head"),
        added: 3,
        removed: 1,
        files: 1,
        paths: ChangedPaths::from_iter([Path::new("src/bell.rs").into()]),
        labels: Vec::new(),
        updated: at(&updated),
        pushed: at(&day(1)),
        checks: Checks::default(),
        conflicts: false,
        reviews: Vec::new(),
        wants_you: false,
        stack: Vec::new(),
    };
    (answer, pull)
}

/// A pull request with something in every field, stacked on one that merged. Its newest commit was
/// made on the 2nd and pushed on the 4th. Amal approved it, then only commented. Noor was
/// asked to look again, which leaves them out of the latest reviews.
fn busy() -> (Value, PullRequest) {
    let (answer, pull) = quiet(12);
    let review =
        |by, state, date| json!({ "author": person(by), "state": state, "submittedAt": day(date) });
    let suite = |number: u64| {
        json!({
            "id": format!("suite-{number}"),
            "createdAt": day(4),
            "app": { "slug": "github-actions" },
            "workflowRun": {
                "runNumber": number, "event": "pull_request", "workflow": { "id": "ci" },
            },
        })
    };
    let build = |number, conclusion| {
        json!({
            "__typename": "CheckRun",
            "name": "build",
            "conclusion": conclusion,
            "startedAt": day(4),
            "completedAt": day(5),
            "detailsUrl": "https://github.com/ferry/ferry/job/1",
            "checkSuite": suite(number),
        })
    };
    let status = json!({
        "__typename": "StatusContext", "context": "harbor", "state": "PENDING", "targetUrl": null,
    });
    let contexts = [build(6, "FAILURE"), build(7, "SUCCESS"), status];
    let stacked = |position, number, state| json!({ "position": position, "pullRequest": { "number": number, "state": state } });
    let answer = with(
        answer,
        json!({
            "author": person("vera"),
            "isDraft": false,
            "labels": { "nodes": [{ "name": "Quick win", "color": "1c8c54" }] },
            "mergeable": "CONFLICTING",
            "viewerLatestReviewRequest": { "id": "request" },
            "latestReviews": { "nodes": [review("amal", "COMMENTED", 9)] },
            "latestOpinionatedReviews": { "nodes": [
                review("noor", "CHANGES_REQUESTED", 6), review("amal", "APPROVED", 7),
            ] },
            "stack": { "entries": { "nodes": [
                stacked(3, 10, "OPEN"), stacked(1, 5, "MERGED"), stacked(2, 12, "OPEN"),
            ] } },
            "commits": { "nodes": [ { "commit": {
                "committedDate": day(2),
                "checkSuites": { "nodes": [{ "createdAt": day(4) }] },
            } } ] },
            "statusCheckRollup": { "id": "rollup", "contexts": page(&contexts) },
        }),
    );
    let review = |by: &'static str, verdict, date| Review {
        by: by.into(),
        verdict,
        at: at(&day(date)),
    };
    let pull = PullRequest {
        author: "vera".into(),
        draft: false,
        labels: vec![Label {
            name: "Quick win".into(),
            color: [0x1c, 0x8c, 0x54],
        }],
        pushed: at(&day(4)),
        checks: Checks {
            passed: 1,
            failed: 0,
            running: 1,
        },
        conflicts: true,
        reviews: vec![
            review("amal", Verdict::Approved, 9),
            review("noor", Verdict::ChangesRequested, 6),
        ],
        wants_you: true,
        stack: vec![12, 10],
        ..pull
    };
    (answer, pull)
}

#[test]
fn every_open_pull_request_is_read_a_part_at_a_time() {
    let api = api(|request| {
        let Request::Query(body) = request else {
            panic!("it knows who is signed in");
        };
        let body: Value = serde_json::from_str(&body)?;
        let pulls = match body["variables"]["after"].as_str() {
            None => page_before("second", &[busy().0, quiet(10).0]),
            Some("second") => page(&[quiet(3).0]),
            Some(after) => panic!("no part starts at {after}"),
        };
        let pulls = with(pulls, json!({ "totalCount": 3 }));
        let data =
            json!({ "viewer": { "login": "vera" }, "repository": { "pullRequests": pulls } });
        Ok(ok(json!({ "data": data })))
    });
    let github = GitHub { api };
    let repository = ferry(&github);
    let first = github.open_pull_requests(&repository, None).unwrap();
    assert_eq!(first.me, "vera");
    assert_eq!(first.total, 3);
    assert_eq!(first.pulls, [busy().1, quiet(10).1]);
    let last = github.open_pull_requests(&repository, first.next.as_ref());
    let last = last.unwrap();
    assert_eq!(last.pulls, [quiet(3).1]);
    assert_eq!(last.next, None);
}

#[test]
fn a_repository_the_token_cant_see_says_who_is_signed_in() {
    for kind in ["NOT_FOUND", "FORBIDDEN"] {
        let api = api(move |_| {
            let error = json!({ "type": kind, "message": "It isn't yours to see" });
            let data = json!({ "viewer": { "login": "vera" }, "repository": null });
            Ok(ok(json!({ "data": data, "errors": [error] })))
        });
        let github = GitHub { api };
        let read = github.open_pull_requests(&ferry(&github), None);
        let hidden = ForgeProblem::Hidden {
            me: "vera".into(),
            token: TokenSource::Variable("GH_TOKEN"),
        };
        assert_eq!(read.unwrap_err().downcast_ref(), Some(&hidden));
    }
}

fn ferry(github: &GitHub) -> ForgeRepository {
    let found = github.find(&["github.com/ferry/ferry".into()]);
    found.unwrap().expect("it's on GitHub")
}
