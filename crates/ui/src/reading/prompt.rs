//! What an agent is asked when comments are copied for one: what to do, then each comment under
//! its file, its lines and their code.

use model::{ReviewComment, ReviewPlace, UnsentComment};

use super::{Subject, snippet::line_numbers};

/// A comment and the code it's on.
pub(super) struct Asked<'a> {
    pub path: String,
    /// Which lines, such as "53-55", or `None` when they're gone or it's on the whole file.
    pub lines: Option<String>,
    pub place: &'a ReviewPlace,
    pub diff: String,
    pub comments: &'a [ReviewComment],
}

impl<'a> Asked<'a> {
    /// About a comment whose page may be closed.
    pub fn of(unsent: &'a UnsentComment) -> Self {
        let code = unsent.code.as_ref();
        let diff = match &unsent.thread.place {
            ReviewPlace::Outdated(diff) => diff.clone(),
            _ => code.map(|code| code.diff.clone()).unwrap_or_default(),
        };
        Self {
            path: unsent.thread.path.to_string_lossy().into_owned(),
            lines: code.and_then(|code| line_numbers(code.lines.iter().copied())),
            place: &unsent.thread.place,
            diff,
            comments: &unsent.thread.comments,
        }
    }
}

/// Asks an agent to address `asked`, which are your own or, when `others`, said by the people
/// it names.
pub(super) fn prompt(subject: &Subject, others: bool, asked: &[Asked]) -> String {
    let whose = if others { "the" } else { "my" };
    let ask = format!(
        "Address {whose} review comments on {}.",
        subject.in_prompt()
    );
    let comments = asked.iter().map(|asked| {
        let place = match (asked.place, &asked.lines) {
            (ReviewPlace::Outdated(_), _) => " (this code has changed since)".to_string(),
            (ReviewPlace::File, _) => " (the whole file)".to_string(),
            (ReviewPlace::Lines { .. }, Some(lines)) => format!(":{lines}"),
            (ReviewPlace::Lines { .. }, None) => " (removed lines)".to_string(),
        };
        let said = asked.comments.iter().map(|comment| match others {
            true => format!("{}: {}", comment.author, comment.text),
            false => comment.text.clone(),
        });
        let said = said.collect::<Vec<_>>().join("\n");
        format!("{}{place}\n{}\n\n{said}", asked.path, asked.diff)
    });
    format!(
        "{ask}\n\n{}",
        comments.collect::<Vec<_>>().join("\n\n---\n\n")
    )
}

#[cfg(test)]
mod tests;
