//! Reads pull requests from GitHub's GraphQL API, with a token from the environment or from
//! GitHub's own command line tool. Only github.com, not a company's own GitHub server.

mod api;
mod checks;
mod cli;
mod find;
mod list;
mod pages;
mod pull;
#[cfg(test)]
mod test_support;
mod token;

use anyhow::Result;
use model::{ForgeRepository, NextPart, PullRequestPart};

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

    /// Only asks GitHub when several of `remotes` are on it, so one is found without a token.
    pub fn find(&self, remotes: &[String]) -> Result<Option<ForgeRepository>> {
        find::find(&self.api, remotes)
    }

    /// The open pull requests from `after` on, or from the start.
    pub fn open_pull_requests(
        &self,
        repository: &ForgeRepository,
        after: Option<&NextPart>,
    ) -> Result<PullRequestPart> {
        list::open(&self.api, repository, after)
    }
}

#[cfg(test)]
mod tests;
