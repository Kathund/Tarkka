//! What Tarkka reads from a forge, a service such as GitHub that hosts repositories and their pull
//! requests, and the trait a backend for one implements.

use std::{fmt, time::SystemTime};

use anyhow::Result;

use crate::{FullPullRequest, NextPart, PullRequestPart};

/// A repository on a forge.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ForgeRepository {
    /// The remote it was found by, as [`crate::remote_key`] writes it, to fetch from.
    pub remote: String,
    /// Such as `github.com`, which `remote` may have another name for.
    pub host: String,
    /// Its path on the host, such as `zed-industries/zed`.
    pub path: String,
}

/// Reads a forge. Its calls block, so a model makes them through [`crate::Backend`]. Reading fails
/// with a [`ForgeProblem`] when it's for one of those reasons.
pub trait ForgeBackend: Send + Sync + fmt::Debug {
    /// The repository that `remotes` lead to, each as [`crate::remote_key`] writes it, or `None`
    /// when no forge this backend knows has one. Of several, it's the one the others are forks
    /// of, or else the first.
    fn find(&self, remotes: &[String]) -> Result<Option<ForgeRepository>>;
    /// The open pull requests from `after` on, or from the start, as many as the backend can read
    /// without a long wait. One updated while the parts are read moves to the first, so read that
    /// again after the last.
    fn open_pull_requests(
        &self,
        repository: &ForgeRepository,
        after: Option<&NextPart>,
    ) -> Result<PullRequestPart>;
    /// The pull request with that number, with every thread and remark.
    fn pull_request(&self, repository: &ForgeRepository, number: usize) -> Result<FullPullRequest>;
}

/// Why a forge couldn't be read, when the person can do something about it or has to wait.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForgeProblem {
    /// There's no token, or the forge no longer takes the one there is.
    NoToken,
    /// The token can't see the repository. Forges answer the same when there's no such repository.
    Hidden,
    /// The forge takes no more requests until then.
    RateLimited { until: SystemTime },
    /// The forge can't be reached.
    Offline,
}

impl fmt::Display for ForgeProblem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::NoToken => "There's no token to sign in with, or it has expired",
            Self::Hidden => "The repository doesn't exist, or your token can't see it",
            Self::RateLimited { .. } => "There were too many requests, so it takes no more for now",
            Self::Offline => "It can't be reached",
        })
    }
}

impl std::error::Error for ForgeProblem {}
