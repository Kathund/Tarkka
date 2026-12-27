//! Reads pull requests from GitHub's GraphQL API, with a token from the environment or from
//! GitHub's own command line tool. Only github.com, not a company's own GitHub server.

#![expect(dead_code, reason = "nothing asks GitHub anything yet")]

mod cli;
mod token;
