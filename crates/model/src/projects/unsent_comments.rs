//! Comments on pull requests that weren't sent, kept until the app quits while no page shows them.

use super::Projects;
use crate::{DiffLine, ForgeRepository, ReviewThread, Rope};

#[derive(Clone, Debug)]
pub struct UnsentComment {
    pub thread: ReviewThread,
    /// `None` for one that's on old code already.
    pub code: Option<CommentedCode>,
    /// Whether it goes in what's sent or copied.
    pub included: bool,
}

/// The lines a comment is on and the file they're in, to find them again once it has changed.
#[derive(Clone, Debug)]
pub struct CommentedCode {
    pub lines: Vec<DiffLine>,
    /// How they read as a diff, for once they're gone.
    pub diff: String,
    pub old: Rope,
    pub new: Rope,
}

impl Projects {
    /// Adds to the ones that are kept already, which another window can have left.
    pub fn keep_unsent(
        &mut self,
        repository: &ForgeRepository,
        number: usize,
        comments: impl IntoIterator<Item = UnsentComment>,
    ) {
        let pull = (repository.clone(), number);
        self.unsent.entry(pull).or_default().extend(comments);
    }

    /// They're the caller's to keep from then on, so two windows never hold the same one.
    pub fn take_unsent(
        &mut self,
        repository: &ForgeRepository,
        number: usize,
    ) -> Vec<UnsentComment> {
        let pull = (repository.clone(), number);
        self.unsent.remove(&pull).unwrap_or_default()
    }
}
