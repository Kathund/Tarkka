//! The forge contract: what every `ForgeBackend` must do with the repository it reads.

use crate::{
    Checks, ForgeBackend, ForgeProblem, ForgeRepository, FullPullRequest, PullRequest, ReviewPlace,
};

/// What the backend under test has to read, which the checks compare its answers with.
pub struct Served {
    /// The repository's remote, as [`crate::remote_key`] writes it.
    pub remote: String,
    /// Every open pull request, the one updated last first. They have to take more than one part.
    pub open: Vec<PullRequest>,
    /// One of `open`, with a thread in each kind of [`ReviewPlace`]. The forge should also have an
    /// older run of one of its checks that failed, which `full` leaves out.
    pub full: FullPullRequest,
}

/// A check of the forge contract, run on a backend that reads what's served.
pub type Check = fn(&dyn ForgeBackend, &Served);

/// Writes the module `$module` with a test for each check of the forge contract. `$set_up` is
/// given the check, makes a backend and a [`Served`] for it to read, and calls the check with
/// them. The network is never part of it. Call [`fails_with`] too, for each [`ForgeProblem`].
#[macro_export]
macro_rules! forge_contract {
    ($module:ident, $set_up:expr) => {
        $crate::forge_contract!(@checks contract_tests($module, $set_up, forge));
    };
    (@checks $then:ident($($with:tt)*)) => {
        $crate::$then! { $($with)*;
            self::{
                a_repository_is_found_among_other_remotes,
                the_parts_add_up_to_every_open_pull_request,
                one_pull_request_reads_with_all_that_was_said,
                a_number_no_pull_request_has_fails,
            },
        }
    };
}

#[doc(hidden)]
pub const CHECKS: &[(&str, Check)] = crate::forge_contract!(@checks contract_table());

fn repository(backend: &dyn ForgeBackend, served: &Served) -> ForgeRepository {
    let found = backend.find(std::slice::from_ref(&served.remote)).unwrap();
    found.expect("the forge has the repository")
}

fn a_repository_is_found_among_other_remotes(backend: &dyn ForgeBackend, served: &Served) {
    let elsewhere = ["/srv/git/ferry", "git.example.com/ferry/ferry"].map(String::from);
    assert_eq!(backend.find(&[]).unwrap(), None);
    assert_eq!(backend.find(&elsewhere).unwrap(), None);
    let [folder, host] = elsewhere;
    let found = backend.find(&[folder, served.remote.clone(), host]);
    assert_eq!(found.unwrap().unwrap().remote, served.remote);
}

fn the_parts_add_up_to_every_open_pull_request(backend: &dyn ForgeBackend, served: &Served) {
    let repository = repository(backend, served);
    let mut open = Vec::new();
    let mut next = None;
    let mut parts = 0;
    loop {
        let part = backend.open_pull_requests(&repository, next.as_ref());
        let part = part.unwrap();
        assert_eq!(part.total, served.open.len());
        assert!(!part.pulls.is_empty(), "part {parts} has none");
        next = part.next;
        open.extend(part.pulls);
        parts += 1;
        if next.is_none() {
            break;
        }
        assert!(parts < served.open.len(), "the parts never end");
    }
    assert!(parts > 1, "one part had them all");
    assert_eq!(open, served.open);
}

fn one_pull_request_reads_with_all_that_was_said(backend: &dyn ForgeBackend, served: &Served) {
    let has = |kind: fn(&ReviewPlace) -> bool| {
        let mut threads = served.full.threads.iter();
        assert!(threads.any(|thread| kind(&thread.place)), "a kind is gone");
    };
    has(|place| matches!(place, ReviewPlace::Lines { .. }));
    has(|place| matches!(place, ReviewPlace::File));
    has(|place| matches!(place, ReviewPlace::Outdated(_)));
    let repository = repository(backend, served);
    let read = backend.pull_request(&repository, served.full.pull.number);
    let read = read.unwrap();
    assert_eq!(read, served.full);
    let counts: Checks = read.checks.iter().collect();
    assert_eq!(read.pull.checks, counts, "the counts the list shows");
}

fn a_number_no_pull_request_has_fails(backend: &dyn ForgeBackend, served: &Served) {
    let numbers = served.open.iter().map(|pull| pull.number);
    let unused = numbers.max().unwrap() + 1;
    let read = backend.pull_request(&repository(backend, served), unused);
    let error = read.unwrap_err();
    assert!(
        !error.is::<ForgeProblem>(),
        "nothing's wrong with the forge"
    );
}

/// Checks that both reads fail with `problem` on a backend whose forge has it.
pub fn fails_with(problem: ForgeProblem, backend: &dyn ForgeBackend, repository: &ForgeRepository) {
    let list = backend.open_pull_requests(repository, None).map(|_| ());
    let one = backend.pull_request(repository, 1).map(|_| ());
    for read in [list, one] {
        let error = read.unwrap_err();
        assert_eq!(error.downcast_ref(), Some(&problem), "{error:#}");
    }
}
