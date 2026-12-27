//! A GitHub that gives invented answers, so no test reaches the network.

use std::fmt;

use anyhow::Result;

use crate::{
    api::{Api, NoAnswer, Reply, Request, Transport},
    cli::Cli,
    token::{Token, Tokens},
};

/// What every test signs in with.
pub(crate) const TOKEN: &str = "not-a-real-token";

/// Answers each request with what the function makes of it.
struct Answers<F>(F);

impl<F> fmt::Debug for Answers<F> {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Answers")
    }
}

impl<F: Fn(Request) -> Result<Reply> + Send + Sync> Transport for Answers<F> {
    fn send(&self, token: &Token, request: Request) -> Result<Reply, NoAnswer> {
        assert_eq!(token.value, TOKEN);
        Ok((self.0)(request)?)
    }
}

/// An API that `answer` answers, signed in through `GH_TOKEN`.
pub(crate) fn api(answer: impl Fn(Request) -> Result<Reply> + Send + Sync + 'static) -> Api {
    Api::new(tokens(), Answers(answer))
}

pub(crate) fn tokens() -> Tokens {
    let variable = |name: &str| (name == "GH_TOKEN").then(|| TOKEN.into());
    Tokens::new(variable, Cli::looking_in(Vec::new()))
}

pub(crate) fn ok(body: impl ToString) -> Reply {
    Reply {
        status: 200,
        body: body.to_string(),
        ..Reply::default()
    }
}
