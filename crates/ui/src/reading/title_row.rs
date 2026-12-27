//! The row over the page: the way back to where it was opened from, what's being read, and the way
//! to every comment.

use components::{BackButton, Button, FadeText};
use gpui::{Context, IntoElement, Window, div, prelude::*};
use theme::{ActiveTheme, Typeset, dp};

use super::{Dismiss, ReadingEvent, ReadingView};
use crate::{shortcut::shortcut, view_callback};

impl ReadingView {
    /// Only the number while the overview is read, which has the rest.
    fn title(&self) -> String {
        match &self.overview {
            Some(overview) if overview.being_read => format!("#{}", overview.pull.number),
            _ => self.subject.title(),
        }
    }

    pub(super) fn title_row(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let colors = &cx.theme().colors;
        let density = cx.density();
        let about = (!self.files.is_empty() || self.waiting() > 0).then(|| {
            let comments = Button::new("comments", format!("Comments {}", self.waiting()))
                .on_click(view_callback(cx, Self::toggle_comments));
            self.arriving(
                div().flex_none().ml_auto().child(comments),
                "about-arriving",
            )
        });
        let back = self.came_from.clone().map(|place| {
            let closed = self.has_something_open(window, cx);
            BackButton::new("way-back", place)
                .keys(shortcut(&Dismiss, cx), closed)
                .on_click(view_callback(cx, |_: &mut Self, _, cx| {
                    cx.emit(ReadingEvent::Left)
                }))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_3()
            .h(density.row_height + dp(10.))
            .map(|row| match back.is_some() {
                true => row.pl(dp(6.)).border_b_1(),
                false => row.pl(density.row_padding),
            })
            .border_color(colors.border_subtle)
            .pr_2()
            .typeset(density.body)
            .text_color(colors.text_muted)
            .children(back)
            .child(
                div()
                    .min_w_0()
                    .child(FadeText::new(self.title(), |colors| colors.surface_app)),
            )
            .children(about)
    }
}
