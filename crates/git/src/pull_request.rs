//! Downloads a pull request's commits without changing any ref, and lists what it changes.

use anyhow::{Context as _, Result, anyhow, bail};
use model::{Comparison, PullRequestCommits, Source, remote_key, short_sha};

use crate::{
    command::{GitFailed, Runner},
    parse,
};

/// Everything here keeps the fetch to its objects. Without a ref or `FETCH_HEAD` to write it takes
/// no lock another fetch needs, so it can run beside one.
const FETCH: &[&str] = &[
    "fetch",
    "--quiet",
    "--no-write-fetch-head",
    // Otherwise a remote set up to track pull requests has its branches moved.
    "--refmap=",
    "--no-tags",
    "--no-recurse-submodules",
    "--no-auto-maintenance",
];

pub(crate) fn has_commits(cli: &Runner<'_>, commits: &PullRequestCommits) -> Result<bool> {
    Ok(has(cli, &commits.base)? && has(cli, &commits.head)?)
}

fn has(cli: &Runner<'_>, sha: &str) -> Result<bool> {
    let commit = format!("{sha}^{{commit}}");
    let mut command = cli.command()?;
    // A partial clone would download the commit to answer, history and all.
    command.env("GIT_NO_LAZY_FETCH", "1");
    command.args(["cat-file", "-e", &commit]);
    let output = command.output().context("couldn't start Git")?;
    Ok(output.status.success())
}

/// Downloads whichever of `commits` the repository lacks.
pub(crate) fn fetch(cli: &Runner<'_>, commits: &PullRequestCommits) -> Result<()> {
    let remote = remote_at(cli, &commits.remote)?;
    let download = |wanted: &[&str]| {
        let downloaded = cli.git(&[FETCH, &["--", &remote], wanted].concat());
        downloaded.map_err(without_command)
    };
    let head = (!has(cli, &commits.head)?).then_some(commits.head_ref.as_str());
    let base = (!has(cli, &commits.base)?).then_some(commits.base.as_str());
    let wanted: Vec<_> = head.into_iter().chain(base).collect();
    download(&wanted)?;
    if !has(cli, &commits.head)? {
        // A force push replaced it. Not every server gives out a commit no ref leads to, so it's
        // only asked for by itself once the ref turns out to lead elsewhere.
        download(&[&commits.head]).with_context(|| {
            let head = short_sha(&commits.head);
            format!("{head} was replaced by a force push, and couldn't be fetched")
        })?;
    }
    Ok(())
}

/// Only what Git said about `error`. The options in [`FETCH`] would push it out of sight.
fn without_command(error: anyhow::Error) -> anyhow::Error {
    match error.downcast_ref::<GitFailed>() {
        Some(failed) if !failed.reason.is_empty() => anyhow!(failed.reason.clone()),
        _ => error,
    }
}

/// The name of the remote whose address is `key`, as [`remote_key`] writes it. Git fetches from a
/// remote's first address, so its others don't count.
fn remote_at(cli: &Runner<'_>, key: &str) -> Result<String> {
    let listed = cli.git(&["remote"])?;
    for name in String::from_utf8_lossy(&listed).lines() {
        let urls = cli.git(&["config", "--get-all", &format!("remote.{name}.url")]);
        let urls = urls.unwrap_or_default();
        let first = String::from_utf8_lossy(&urls);
        if first.lines().next().map(remote_key).as_deref() == Some(key) {
            return Ok(name.to_owned());
        }
    }
    bail!("the repository has no remote at {key}")
}

/// What `commits` change, which the repository must have.
pub(crate) fn compare(cli: &Runner<'_>, commits: &PullRequestCommits) -> Result<Comparison> {
    let (base, head) = (commits.base.as_str(), commits.head.as_str());
    let start = cli.git(&["merge-base", base, head]).with_context(|| {
        format!(
            "{} and {} have no commit in common, as when a shallow clone leaves it out",
            short_sha(base),
            short_sha(head)
        )
    })?;
    let start = String::from_utf8(start)?.trim().to_owned();
    let differences =
        cli.git(&[parse::DIFFERENCES, &["--numstat", &start, head, "--"]].concat())?;
    Ok(Comparison {
        source: Source::Between {
            from: start.into(),
            to: head.to_owned().into(),
        },
        files: parse::compared_files(&differences),
    })
}
