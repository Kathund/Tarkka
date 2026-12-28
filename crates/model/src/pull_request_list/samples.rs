//! Lists that stay partway through being read, or stopped, for mocks and tests.

use std::time::SystemTime;

use gpui::{App, AppContext, Entity, Task};

use super::*;
use crate::fixtures::{FakeForge, as_of};

impl PullRequestList {
    fn sample() -> Self {
        let forge: Arc<dyn ForgeBackend> = Arc::new(FakeForge::default());
        Self::new(Backend::new(forge, Origin::Forge), Vec::new())
    }

    /// Being read, with no answer yet.
    pub fn asked() -> Self {
        Self {
            reading: Some(Task::ready(())),
            ..Self::sample()
        }
    }

    /// `pulls`, read to the end at `at`.
    pub fn read_whole(pulls: PullRequests, at: SystemTime) -> Self {
        Self {
            repository: Some(ForgeRepository {
                remote: "github.com/ferry/ferry".into(),
                path: "ferry/ferry".into(),
                issues: "https://github.com/ferry/ferry/issues/".into(),
            }),
            total: pulls.open.len(),
            pulls: Some(pulls),
            ended: Some(Ended {
                started: at,
                parts: 1,
            }),
            ..Self::sample()
        }
    }

    /// Being read, with the first `read` of `pulls` in.
    pub fn partly_read(mut pulls: PullRequests, read: usize) -> Self {
        let total = pulls.open.len();
        pulls.open.truncate(read);
        let round = Round {
            read: pulls.open.iter().map(|pull| pull.number).collect(),
            parts: 1,
            ..Round::new(as_of())
        };
        Self {
            total,
            pulls: Some(pulls),
            round: Some(round),
            ..Self::asked()
        }
    }

    /// Being read again, with no answer yet.
    pub fn asked_again(mut self) -> Self {
        self.reading = Some(Task::ready(()));
        self
    }

    /// The list of the repository with that remote, none of it read because of `unread`.
    pub fn unread_of(remote: &str, unread: Unread) -> Self {
        let (_, path) = remote.split_once('/').expect("it's host/path");
        Self {
            remotes: vec![remote.into()],
            repository: Some(ForgeRepository {
                remote: remote.into(),
                path: path.into(),
                issues: format!("https://{remote}/issues/"),
            }),
            unread: Some(unread),
            ..Self::sample()
        }
    }

    /// As when a round stops because of `unread`.
    pub fn stopped(mut self, unread: Unread) -> Self {
        self.reading = None;
        self.unread = Some(unread);
        self
    }
}

/// The list of `pulls`, just read to the end.
pub fn just_read(pulls: PullRequests, cx: &mut App) -> Entity<PullRequestList> {
    cx.new(|_| PullRequestList::read_whole(pulls, as_of()))
}
