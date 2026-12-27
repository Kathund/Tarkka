//! Reads pull requests from GitHub's GraphQL API, with a token from the environment or from
//! GitHub's own command line tool. Only github.com, not a company's own GitHub server.

mod api;
#[expect(dead_code, reason = "the list of pull requests will read them")]
mod checks;
mod cli;
mod find;
#[expect(dead_code, reason = "only the checks are read in pages yet")]
mod pages;
#[cfg(test)]
mod test_support;
mod token;

use anyhow::Result;
use model::ForgeRepository;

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
}
