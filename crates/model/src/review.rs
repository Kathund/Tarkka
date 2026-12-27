//! What people said about a set of changes, as a forge keeps it.

use std::{path::PathBuf, time::SystemTime};

use crate::{ForgeId, Verdict};

/// A line of a file's diff, by its place in the text it's in, counted from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DiffLine {
    /// In the new text, changed or not.
    New(usize),
    /// Removed, so only in the old text.
    Old(usize),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewComment {
    pub author: String,
    pub text: String,
    /// `None` for one that's only on this machine.
    pub on_forge: Option<CommentOnForge>,
}

/// What the forge knows about a comment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommentOnForge {
    pub id: ForgeId,
    pub at: SystemTime,
    /// Whether it's in a review its author hasn't sent, so only they can see it.
    pub pending: bool,
}

/// Where a thread is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReviewPlace {
    /// On the lines from `first` through `last`, in the order the diff has them.
    Lines { first: DiffLine, last: DiffLine },
    /// On the file as a whole.
    File,
    /// On code that has changed since, as the diff was then, each line after its `+`, `-` or
    /// space.
    Outdated(String),
}

/// A comment on a file or some of its lines, and the replies to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReviewThread {
    pub path: PathBuf,
    pub place: ReviewPlace,
    pub comments: Vec<ReviewComment>,
    pub resolved: bool,
    /// `None` for one that's only on this machine.
    pub on_forge: Option<ThreadOnForge>,
}

/// What the forge knows about a thread, and what it lets the person looking do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ThreadOnForge {
    pub id: ForgeId,
    pub can_reply: bool,
    /// Whether they may resolve it, or reopen it once it's resolved.
    pub can_resolve: bool,
}

impl ReviewComment {
    /// One that's only on this machine.
    pub fn local(author: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            author: author.into(),
            text: text.into(),
            on_forge: None,
        }
    }
}

impl ReviewThread {
    /// One that's only on this machine.
    pub fn local(path: PathBuf, place: ReviewPlace, comments: Vec<ReviewComment>) -> Self {
        Self {
            path,
            place,
            comments,
            resolved: false,
            on_forge: None,
        }
    }
}

/// Something said about a pull request as a whole: a comment, or what a review says beside its
/// threads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remark {
    pub id: ForgeId,
    pub author: String,
    /// Whether a program wrote it, such as one that reports coverage.
    pub by_bot: bool,
    /// Markdown. Empty only for a review that approved, asked for changes or was dismissed
    /// without a word.
    pub text: String,
    pub at: SystemTime,
    /// `None` for a comment that isn't a review's.
    pub verdict: Option<Verdict>,
}
