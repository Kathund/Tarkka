//! Something a model reads off the UI thread: still being read, read, or failed with why.

use std::fmt;

use gpui::SharedString;

use crate::GitProblem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load<T> {
    Loading,
    Ready(T),
    Failed(ReadError),
}

/// Why something couldn't be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// The Git on this machine can't be used, so nothing it's asked for can be read.
    Git(GitProblem),
    /// Any other reason, worded as its notice is.
    Other(SharedString),
}

impl From<&anyhow::Error> for ReadError {
    fn from(error: &anyhow::Error) -> Self {
        match error.downcast_ref::<GitProblem>() {
            Some(problem) => Self::Git(problem.clone()),
            None => Self::Other(format!("{error:#}").into()),
        }
    }
}

impl From<&'static str> for ReadError {
    fn from(why: &'static str) -> Self {
        Self::Other(why.into())
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::Git(problem) => problem.fmt(f),
            Self::Other(why) => f.write_str(why),
        }
    }
}

impl<T> Load<T> {
    pub fn ready(&self) -> Option<&T> {
        match self {
            Load::Ready(value) => Some(value),
            Load::Loading | Load::Failed(_) => None,
        }
    }

    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> Load<U> {
        match self {
            Load::Loading => Load::Loading,
            Load::Ready(value) => Load::Ready(f(value)),
            Load::Failed(why) => Load::Failed(why),
        }
    }

    pub(crate) fn failed(error: &anyhow::Error) -> Self {
        Load::Failed(error.into())
    }
}
