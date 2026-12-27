//! Draws what's under the open comment in the list.

use std::iter;

use components::{Button, ButtonRow, DiffRow, LineKind, ScrollBox};
use gpui::{AnyElement, App, Context, Div, Entity, IntoElement, Pixels, Window, div, prelude::*};
use model::{Document, ReviewPlace, SyntaxViewport};
use theme::{ActiveTheme, Typeset};

use super::{
    super::{
        GoToLines, ReadingView,
        comments::{Comment, Status},
        snippet::{SnippetRow, shortened, snippet},
    },
    Copying,
};
use crate::{
    editor::{LineStyle, code_style},
    shortcut::shortcut,
    view_callback,
};

impl ReadingView {
    /// Has the code the comment is on, and what can be done with it.
    pub(super) fn comment_detail(
        &self,
        comment: &Comment,
        width: Pixels,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let id = comment.id;
        let copy = self.copy_button(Copying::Open, "Copy this as prompt", cx);
        let go = comment.lines().map(|_| {
            Button::new("go-to-lines", "Go to line")
                .when_some(shortcut(&GoToLines, cx), Button::shortcut)
                .on_click(view_callback(cx, |this: &mut Self, window, cx| {
                    this.go_to_lines(&GoToLines, window, cx)
                }))
        });
        let changes = (comment.status == Status::Unsent).then(|| {
            let edit = comment.lines().map(|_| {
                Button::new("edit-comment", "Edit").on_click(view_callback(
                    cx,
                    move |this: &mut Self, window, cx| {
                        this.close_comments(false, window, cx);
                        this.edit_comment(id, window, cx);
                    },
                ))
            });
            let delete = Button::new("delete-comment", "Delete").on_click(view_callback(
                cx,
                move |this: &mut Self, _, cx| {
                    this.comment_list.chosen = None;
                    this.delete_comment(id, cx);
                },
            ));
            edit.into_iter().chain([delete])
        });
        let buttons = ButtonRow::new(
            width,
            iter::once(copy).chain(go),
            changes.into_iter().flatten(),
        );
        div()
            .child(
                self.comment_code(comment, &self.viewport, window, cx)
                    .mt_1p5()
                    .mb_2p5(),
            )
            .child(buttons)
    }

    /// The code it's on, with the colors it has for `viewport`.
    pub(in crate::reading) fn comment_code(
        &self,
        comment: &Comment,
        viewport: &SyntaxViewport,
        window: &Window,
        cx: &App,
    ) -> Div {
        let theme = cx.theme();
        let style = code_style(window, cx);
        let style = LineStyle {
            viewport,
            text: &style,
            wrap: None,
        };
        let rows: Vec<AnyElement> = match &comment.thread.place {
            ReviewPlace::Outdated(diff) => diff.lines().map(outdated_line).collect(),
            ReviewPlace::File => Vec::new(),
            ReviewPlace::Lines { .. } => {
                let code = self.code_of(comment).map(|(document, rows)| {
                    let document = document.read(cx);
                    let rows = rows.iter();
                    rows.map(|row| snippet_line(row, document, &style, cx))
                        .collect()
                });
                code.unwrap_or_default()
            }
        };
        let code = div()
            .flex()
            .flex_col()
            .font_family(theme.fonts.code.clone())
            .typeset(cx.density().code)
            .text_color(theme.colors.text)
            .children(rows);
        let code = ScrollBox::new(("comment-code", comment.id), code)
            .background(|colors| colors.surface_app);
        div().child(code)
    }

    /// The lines to show of the code it's on, and the file they're in.
    pub(in crate::reading) fn code_of(
        &self,
        comment: &Comment,
    ) -> Option<(&Entity<Document>, Vec<SnippetRow>)> {
        let document = self.files[comment.file?].file.document.as_ref()?;
        let rows = self.comment_rows(comment)?;
        Some((document, shortened(snippet(&self.lines, rows))))
    }
}

fn snippet_line(row: &SnippetRow, document: &Document, style: &LineStyle, cx: &App) -> AnyElement {
    let line = |row| match style.draw(document, row, cx) {
        Some(line) => line.into_any_element(),
        None => div().into_any_element(),
    };
    match row {
        SnippetRow::Line(row) => line(row),
        SnippetRow::Above(row) => div().opacity(0.65).child(line(row)).into_any_element(),
        SnippetRow::Cut(count) => {
            let cut = div()
                .text_color(cx.theme().colors.text_faint)
                .child(format!("{count} more lines"));
            DiffRow::new(LineKind::Context, None, cut).into_any_element()
        }
    }
}

/// The code has changed since. `line` starts with its `+`, `-` or space.
fn outdated_line(line: &str) -> AnyElement {
    let (kind, text) = match line.split_at_checked(1) {
        Some(("+", text)) => (LineKind::Added, text),
        Some(("-", text)) => (LineKind::Removed, text),
        Some((" ", text)) => (LineKind::Context, text),
        _ => (LineKind::Context, line),
    };
    DiffRow::new(kind, None, text.to_string()).into_any_element()
}
