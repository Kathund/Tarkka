//! Asks GitHub's API a question and reads the answer, or the [`ForgeProblem`] that kept it from
//! answering.

use std::{
    fmt,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use anyhow::{Context as _, Result, bail};
use model::{ForgeProblem, ForgeRepository};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::{Value, json};
use ureq::http::{HeaderValue, header};

use crate::token::{Token, Tokens};

/// How long to wait when GitHub refuses a burst of requests without saying for how long, which its
/// documentation asks for.
const BURST_WAIT: Duration = Duration::from_secs(60);

pub(crate) enum Request {
    /// A GraphQL query, as the JSON to send.
    Query(String),
    /// Who the token belongs to. It's counted apart from queries, so it still works once those have
    /// run out.
    Me,
}

/// What GitHub sent back, whatever its status.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reply {
    pub status: u16,
    pub body: String,
    /// How many seconds to wait, once it has had too many requests at once.
    pub retry_after: Option<u64>,
    /// How much of the hour's limit is left.
    pub remaining: Option<u64>,
    /// When the hour ends, in seconds since 1970.
    pub reset: Option<u64>,
}

/// Carries a request to GitHub, or in a test to an invented answer.
pub(crate) trait Transport: fmt::Debug + Send + Sync {
    fn send(&self, token: &Token, request: Request) -> Result<Reply>;
}

#[derive(Debug)]
pub(crate) struct Api {
    tokens: Tokens,
    transport: Box<dyn Transport>,
}

/// What GitHub has on a repository, and the name the person looking goes by there.
pub(crate) struct About<T> {
    pub me: String,
    pub repository: T,
}

#[derive(Deserialize)]
struct AboutAnswer<T> {
    viewer: UserAnswer,
    repository: Option<T>,
}

#[derive(Deserialize)]
struct UserAnswer {
    login: String,
}

/// The JSON a query is answered with.
#[derive(Deserialize)]
struct Answer<T> {
    data: Option<T>,
    #[serde(default)]
    errors: Vec<ErrorAnswer>,
}

/// One thing GitHub couldn't answer. The rest of the data can still be there.
#[derive(Deserialize)]
struct ErrorAnswer {
    #[serde(rename = "type")]
    kind: Option<String>,
    message: String,
}

/// The token may not ask for part of a query, such as a team's name, which takes `read:org`.
#[derive(Debug)]
pub(crate) struct MissingScope(String);

impl fmt::Display for MissingScope {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for MissingScope {}

impl ErrorAnswer {
    /// Whether it's only about something the token can't see. Anything else, such as GitHub running
    /// out of time, leaves a null that would read as if there was nothing.
    fn is_unseen(&self) -> bool {
        matches!(self.kind.as_deref(), Some("NOT_FOUND" | "FORBIDDEN"))
    }

    fn is_limit(&self) -> bool {
        self.kind.as_deref() == Some("RATE_LIMITED") || self.message.contains("rate limit")
    }
}

impl Api {
    pub(crate) fn new(tokens: Tokens, transport: impl Transport + 'static) -> Self {
        Self {
            tokens,
            transport: Box::new(transport),
        }
    }

    /// The answer to a GraphQL query. What the token can't see is null in it.
    pub(crate) fn ask<T: DeserializeOwned>(&self, query: &str, variables: Value) -> Result<T> {
        self.ask_with(&self.tokens.token()?, query, variables)
    }

    /// The answer to a query about `repository`, which has to ask for `viewer { login }` too and
    /// find the repository by `$owner` and `$name`.
    pub(crate) fn ask_about<T: DeserializeOwned>(
        &self,
        repository: &ForgeRepository,
        query: &str,
        mut variables: Value,
    ) -> Result<About<T>> {
        let (owner, name) = repository.path.split_once('/').unwrap_or_default();
        variables["owner"] = owner.into();
        variables["name"] = name.into();
        let token = self.tokens.token()?;
        let seen: AboutAnswer<T> = self.ask_with(&token, query, variables)?;
        let me = seen.viewer.login;
        match seen.repository {
            Some(repository) => Ok(About { me, repository }),
            None => Err(ForgeProblem::Hidden {
                me: me.into(),
                token: token.source,
            }
            .into()),
        }
    }

    fn ask_with<T: DeserializeOwned>(
        &self,
        token: &Token,
        query: &str,
        variables: Value,
    ) -> Result<T> {
        let body = json!({ "query": query, "variables": variables }).to_string();
        let reply = self.transport.send(token, Request::Query(body))?;
        match reply.status {
            200 => {}
            401 => {
                let token = token.source;
                return Err(ForgeProblem::Refused { token }.into());
            }
            status => {
                if let Some(problem) = self.limit(token, &reply) {
                    return Err(problem.into());
                }
                bail!("GitHub answered {status}{}", said(&reply.body));
            }
        }
        let answer: Answer<T> =
            serde_json::from_str(&reply.body).context("couldn't read GitHub's answer")?;
        if answer.errors.iter().any(ErrorAnswer::is_limit) {
            let problem = self.limit(token, &reply);
            return Err(problem.unwrap_or_else(|| wait(BURST_WAIT)).into());
        }
        let scope = |fault: &&ErrorAnswer| fault.kind.as_deref() == Some("INSUFFICIENT_SCOPES");
        if let Some(fault) = answer.errors.iter().find(scope) {
            return Err(MissingScope(fault.message.clone()).into());
        }
        match answer.data {
            Some(data) if answer.errors.iter().all(ErrorAnswer::is_unseen) => Ok(data),
            _ => {
                let said = answer.errors.iter().map(|fault| fault.message.as_str());
                let said: Vec<_> = said.collect();
                bail!("GitHub couldn't answer: {}", said.join(" "));
            }
        }
    }

    /// The limit `reply` says was reached, if it's about one.
    fn limit(&self, token: &Token, reply: &Reply) -> Option<ForgeProblem> {
        if let Some(seconds) = reply.retry_after {
            return Some(wait(Duration::from_secs(seconds)));
        }
        if let (Some(0), Some(reset)) = (reply.remaining, reply.reset) {
            return Some(ForgeProblem::RateLimited {
                until: UNIX_EPOCH + Duration::from_secs(reset),
                me: self.me(token).map(Into::into),
            });
        }
        let burst = matches!(reply.status, 403 | 429) && reply.body.contains("rate limit");
        burst.then(|| wait(BURST_WAIT))
    }

    fn me(&self, token: &Token) -> Option<String> {
        let reply = self.transport.send(token, Request::Me).ok()?;
        let me: UserAnswer = serde_json::from_str(&reply.body).ok()?;
        Some(me.login)
    }
}

/// A limit on bursts, which ends after `delay`. Asking who is signed in would add to the burst.
fn wait(delay: Duration) -> ForgeProblem {
    ForgeProblem::RateLimited {
        until: SystemTime::now() + delay,
        me: None,
    }
}

/// The reason in an answer that isn't a query's, to follow its status.
fn said(body: &str) -> String {
    #[derive(Deserialize)]
    struct RefusalAnswer {
        message: String,
    }
    let said = serde_json::from_str(body);
    said.map_or_else(
        |_| String::new(),
        |RefusalAnswer { message }| format!(": {message}"),
    )
}

/// The real GitHub.
#[derive(Debug)]
pub(crate) struct Http {
    agent: ureq::Agent,
    address: String,
}

impl Default for Http {
    fn default() -> Self {
        Self::at("https://api.github.com")
    }
}

impl Http {
    fn at(address: &str) -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(true)
            .http_status_as_error(false)
            .user_agent("Tarkka")
            .timeout_connect(Some(Duration::from_secs(15)))
            // GitHub gives up on a query after 10 seconds itself.
            .timeout_global(Some(Duration::from_secs(60)));
        Self {
            agent: config.build().into(),
            address: address.into(),
        }
    }
}

impl Transport for Http {
    fn send(&self, token: &Token, request: Request) -> Result<Reply> {
        let bearer = HeaderValue::from_str(&format!("Bearer {}", token.value));
        // Its error doesn't say what's in the token, only that it can't be sent.
        let mut bearer = bearer.context("the token has characters no token can have")?;
        bearer.set_sensitive(true);
        let response = match request {
            Request::Query(body) => (self.agent.post(format!("{}/graphql", self.address)))
                .header(header::AUTHORIZATION, bearer)
                .content_type("application/json")
                .send(body),
            Request::Me => (self.agent.get(format!("{}/user", self.address)))
                .header(header::AUTHORIZATION, bearer)
                .call(),
        };
        let mut response = response.map_err(unreachable)?;
        let number = |name| {
            let value = response.headers().get(name)?;
            value.to_str().ok()?.parse().ok()
        };
        Ok(Reply {
            status: response.status().as_u16(),
            retry_after: number("retry-after"),
            remaining: number("x-ratelimit-remaining"),
            reset: number("x-ratelimit-reset"),
            body: response.body_mut().read_to_string().map_err(unreachable)?,
        })
    }
}

/// [`ForgeProblem::Offline`] when `error` is about the way to GitHub. A TLS error is, since a
/// network that wants a sign-in first answers in GitHub's place.
fn unreachable(error: ureq::Error) -> anyhow::Error {
    use ureq::Error::{
        BodyStalled, ConnectProxyFailed, ConnectionFailed, HostNotFound, Io, Rustls, Timeout, Tls,
    };
    match error {
        BodyStalled
        | ConnectProxyFailed(_)
        | ConnectionFailed
        | HostNotFound
        | Io(_)
        | Rustls(_)
        | Timeout(_)
        | Tls(_) => ForgeProblem::Offline.into(),
        error => anyhow::Error::new(error).context("couldn't ask GitHub"),
    }
}

#[cfg(test)]
mod tests;
