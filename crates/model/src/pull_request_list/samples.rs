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
            total: pulls.open.len(),
            pulls: Some(pulls),
            ended: Some(Ended {
                started: at,
                parts: 1,
            }),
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
