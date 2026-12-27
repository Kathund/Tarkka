//! A `ForgeBackend` that answers from the ferry company's pull requests, a part at a time.

use std::sync::Mutex;

use anyhow::{Context as _, Result};

use super::pull_requests::{busy, discussed, unsaid};
use crate::{
    ForgeBackend, ForgeProblem, ForgeRepository, FullPullRequest, NextPart, PullRequestPart,
    PullRequests,
};

/// The only host it knows. Every repository there has the same pull requests.
const HOST: &str = "github.com";
/// How many pull requests are in a part.
const PART: usize = 25;

#[derive(Debug)]
pub struct FakeForge {
    pulls: Mutex<PullRequests>,
    failing: Mutex<Option<ForgeProblem>>,
}

impl Default for FakeForge {
    fn default() -> Self {
        Self::new(busy())
    }
}

impl FakeForge {
    pub fn new(pulls: PullRequests) -> Self {
        Self {
            pulls: Mutex::new(pulls),
            failing: Mutex::default(),
        }
    }

    /// Answers with `pulls` from now on, as after someone pushes or merges.
    pub fn serve(&self, pulls: PullRequests) {
        *self.pulls.lock().expect("not poisoned") = pulls;
    }

    /// Every read fails with `problem` from now on, or works again with `None`.
    pub fn fail(&self, problem: Option<ForgeProblem>) {
        *self.failing.lock().expect("not poisoned") = problem;
    }

    fn refuse(&self) -> Result<()> {
        match self.failing.lock().expect("not poisoned").clone() {
            Some(problem) => Err(problem.into()),
            None => Ok(()),
        }
    }
}

impl ForgeBackend for FakeForge {
    fn find(&self, remotes: &[String]) -> Result<Option<ForgeRepository>> {
        Ok(remotes.iter().find_map(|remote| {
            let (host, path) = remote.split_once('/')?;
            (host == HOST).then(|| ForgeRepository {
                remote: remote.clone(),
                host: host.into(),
                path: path.into(),
            })
        }))
    }

    fn open_pull_requests(
        &self,
        _: &ForgeRepository,
        after: Option<&NextPart>,
    ) -> Result<PullRequestPart> {
        self.refuse()?;
        let pulls = self.pulls.lock().expect("not poisoned");
        let open = &pulls.open;
        let start = after.map_or(Ok(0), |NextPart(start)| start.parse())?;
        let end = open.len().min(start + PART);
        Ok(PullRequestPart {
            me: pulls.me.clone(),
            pulls: open[start..end].to_vec(),
            total: open.len(),
            next: (end < open.len()).then(|| NextPart(end.to_string())),
        })
    }

    fn pull_request(&self, _: &ForgeRepository, number: usize) -> Result<FullPullRequest> {
        self.refuse()?;
        let pulls = self.pulls.lock().expect("not poisoned");
        let pull = pulls.get(number);
        let pull = pull.with_context(|| format!("there's no pull request #{number}"))?;
        let discussed = discussed();
        Ok(match *pull == discussed.pull {
            true => discussed,
            false => unsaid(pull.clone()),
        })
    }
}

#[cfg(test)]
mod tests;
