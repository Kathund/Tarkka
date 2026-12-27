//! A comment on a pull request's code, as a row of its author's review that opens to the code and
//! the replies.

use std::collections::BTreeMap;

use components::{Button, ButtonStyle, Said, ThreadRow};
use gpui::{AnyElement, App, Context, Pixels, SharedString, Window, prelude::*};
use markdown::Document;
use model::{DiffLine, ForgeId, ReviewPlace, ReviewThread};

use super::{Conversation, review::Review};
use crate::{
    editor::{self, request_colors},
    reading::{ReadingView, snippet::SnippetRow, thread_state::ThreadState},
    view_callback, view_callback_with,
};

pub(super) struct LineComment {
    pub id: ForgeId,
    pub resolved: bool,
    pub state: ThreadState,
    place: SharedString,
    /// For its one line, which has the start of the first and only who wrote the others. Once it's
    /// open, the comment on the page has the rest.
    said: Vec<Said>,
}

impl LineComment {
    /// `None` for one that isn't on the forge.
    pub fn new(thread: &ReviewThread, issues: &str) -> Option<Self> {
        let said = thread.comments.iter().enumerate().map(|(nth, comment)| {
            let text = match nth {
                0 => Document::comment_in(&comment.text, issues),
                _ => Document::default(),
            };
            Said::new(comment.author.clone(), text.into())
        });
        Some(Self {
            id: thread.on_forge.as_ref()?.id.clone(),
            resolved: thread.resolved,
            state: ThreadState::new(false),
            place: place(thread).into(),
            said: said.collect(),
        })
    }
}

/// Such as "hold.rs:10-12".
fn place(thread: &ReviewThread) -> String {
    let name = thread.path.file_name().unwrap_or(thread.path.as_os_str());
    let name = name.to_string_lossy();
    match thread.place {
        ReviewPlace::File => name.into_owned(),
        ReviewPlace::Outdated(_) => format!("{name}, old code"),
        ReviewPlace::Lines { first, last } => match (first, last) {
            (DiffLine::New(first), DiffLine::New(last)) if first != last => {
                format!("{name}:{}-{}", first + 1, last + 1)
            }
            (_, DiffLine::New(line)) | (DiffLine::New(line), _) => format!("{name}:{}", line + 1),
            _ => format!("{name}, removed"),
        },
    }
}

impl ReadingView {
    /// The one at `at.1` in the review at `at.0`.
    pub(super) fn line_comment_row(
        &self,
        at: (usize, usize),
        review: &Review,
        width: Pixels,
        window: &Window,
        cx: &Context<Self>,
    ) -> AnyElement {
        let line_comment = &review.line_comments[at.1];
        let id = SharedString::from(format!("line-comment-{}-{}", at.0, at.1));
        let row = |said| ThreadRow::new(id, line_comment.place.clone(), said, width);
        // These come with the files.
        let Some(comment) = self.comments.on_forge(&line_comment.id) else {
            return row(line_comment.said.clone()).into_any_element();
        };
        let toggle = view_callback(cx, move |this: &mut Self, _, cx| {
            this.toggle_line_comment(at, cx)
        });
        if !line_comment.state.is_open() {
            return row(line_comment.said.clone())
                .resolved(line_comment.resolved)
                .on_click(toggle)
                .into_any_element();
        }
        let now = self.projects.read(cx).now();
        let viewport = self.overview.as_ref().map(|it| &it.conversation.viewport);
        let code = viewport.filter(|_| !comment.is_on_file());
        let go = match comment.is_on_file() {
            true => Some("Go to file"),
            false => comment.lines().map(|_| "Go to line"),
        };
        let comment_id = comment.id;
        let go = go.filter(|_| comment.file.is_some()).map(|label| {
            Button::new("go-to-comment", label)
                .style(ButtonStyle::Quiet)
                .small()
                .on_click(view_callback(cx, move |this: &mut Self, window, cx| {
                    this.go_to_comment(comment_id, window, cx);
                    window.focus(&this.focus_handle, cx);
                }))
        });
        row(comment.said_by(&line_comment.state, now).collect())
            .open(true)
            .when_some(code, |row, viewport| {
                row.code(self.comment_code(comment, viewport, window, cx))
            })
            .when_some(go, ThreadRow::end)
            .on_click(toggle)
            .on_turn(view_callback_with(
                cx,
                move |this: &mut Self, part, _, cx| {
                    this.change_line_comment(at, |state| state.turn(part), cx)
                },
            ))
            .into_any_element()
    }

    /// Asks for the colors of the code that open ones are on, while the overview shows.
    pub(in crate::reading) fn color_line_comments(&self, cx: &mut App) {
        let Some((overview, height)) = self.overview.as_ref().zip(self.overview_height()) else {
            return;
        };
        if self.scroll_top() >= height {
            return;
        }
        let Conversation {
            reviews, viewport, ..
        } = &overview.conversation;
        // A file's are asked for together, since asking again lets go of what was asked before.
        let mut wanted: BTreeMap<usize, Vec<editor::Row>> = BTreeMap::new();
        let comments = reviews.iter().flat_map(|review| &review.line_comments);
        for open in comments.filter(|comment| comment.state.is_open()) {
            let Some(comment) = self.comments.on_forge(&open.id) else {
                continue;
            };
            let rows = self.code_of(comment).map(|(_, rows)| rows);
            let rows = rows.into_iter().flatten().filter_map(SnippetRow::code);
            if let Some(file) = comment.file {
                wanted.entry(file).or_default().extend(rows);
            }
        }
        for (file, rows) in wanted {
            if let Some(document) = &self.files[file].file.document {
                request_colors(document, viewport, &rows, &rows, cx);
            }
        }
    }

    pub(in crate::reading) fn toggle_line_comment(
        &mut self,
        at: (usize, usize),
        cx: &mut Context<Self>,
    ) {
        self.change_line_comment(at, ThreadState::toggle, cx);
    }

    fn change_line_comment(
        &mut self,
        (review, at): (usize, usize),
        change: impl FnOnce(&mut ThreadState),
        cx: &mut Context<Self>,
    ) {
        let change = |review: &mut Review| {
            if let Some(comment) = review.line_comments.get_mut(at) {
                change(&mut comment.state);
            }
        };
        self.change_review(review, change, cx);
    }
}
