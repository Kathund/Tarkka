//! Reads pull requests from GitHub's GraphQL API, with a token from the environment or from
//! GitHub's own command line tool. Only github.com, not a company's own GitHub server.
//!
//! A type whose name ends in `Answer` is a piece of GitHub's JSON, with only the fields a query asks
//! for, and optional where GitHub's schema says they may be null. What the app works with is in
//! `model`.

mod api;
mod checks;
mod cli;
mod find;
mod full;
mod list;
mod pages;
mod pull;
#[cfg(test)]
mod test_support;
mod token;

use anyhow::Result;
use model::{ForgeBackend, ForgeRepository, FullPullRequest, NextPart, PullRequestPart};

#[derive(Debug)]
pub struct GitHub {
    api: api::Api,
}

impl GitHub {
    /// Reads the token variables and the `PATH` once, here.
    pub fn from_env() -> Self {
        let tokens = token::Tokens::from_env();
        Self {
            api: api::Api::new(tokens, api::Http::default()),
        }
    }
}

impl ForgeBackend for GitHub {
    /// Only asks GitHub when several of `remotes` are on it, so one is found without a token.
    fn find(&self, remotes: &[String]) -> Result<Option<ForgeRepository>> {
        find::find(&self.api, remotes)
    }

    fn open_pull_requests(
        &self,
        repository: &ForgeRepository,
        after: Option<&NextPart>,
    ) -> Result<PullRequestPart> {
        list::open(&self.api, repository, after)
    }

    fn pull_request(&self, repository: &ForgeRepository, number: usize) -> Result<FullPullRequest> {
        full::read(&self.api, repository, number)
    }
}

#[cfg(test)]
mod tests;
