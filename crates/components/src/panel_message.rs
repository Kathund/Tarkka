//! What a panel shows in place of its content until it's read: a spinner, or why it can't be read.

use gpui::{App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, Dp, IconSize, Typeset, dp};

use crate::{Button, ButtonStyle, IconName, Spinner, Tone, child_id, error_text::ErrorText};

/// The widest the text runs, so it stays readable in a wide panel.
const MAX_WIDTH: Dp = dp(480.);

#[derive(IntoElement)]
pub struct PanelMessage {
    id: ElementId,
    state: State,
}

enum State {
    Loading(SharedString),
    Failed {
        title: SharedString,
        detail: SharedString,
        retry: Option<Button>,
    },
}

impl PanelMessage {
    /// A spinner over `label`, such as "Reading changes".
    pub fn loading(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            state: State::Loading(label.into()),
        }
    }

    /// `title`, such as "Couldn't read changes", over `detail`, the error that says why.
    pub fn failed(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            state: State::Failed {
                title: title.into(),
                detail: detail.into(),
                retry: None,
            },
        }
    }

    /// Adds Try again under the text, which calls `handler`. A spinner has none.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        if let State::Failed { retry, .. } = &mut self.state {
            let button = Button::new(child_id(&self.id, "retry"), "Try again")
                .icon(IconName::RefreshCw)
                .style(ButtonStyle::Outline)
                .small()
                .on_click(handler);
            *retry = Some(button);
        }
        self
    }
}

impl RenderOnce for PanelMessage {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let density = cx.density();
        let message = div()
            .min_h_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .px_4()
            .py_2()
            .text_center();
        let message = match self.state {
            State::Loading(label) => message
                .child(Spinner::new(child_id(&self.id, "spinner")).size(IconSize::Large))
                .child(
                    div()
                        .typeset(density.small)
                        .text_color(colors.text_faint)
                        .child(label),
                ),
            State::Failed {
                title,
                detail,
                retry,
            } => message
                .children(Tone::Error.icon(IconSize::Large, colors))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        // Wraps to what's there, not to the widest button.
                        .w_full()
                        .max_w(MAX_WIDTH)
                        .gap(dp(6.))
                        .child(
                            div()
                                .max_w_full()
                                .typeset(density.body)
                                .text_color(colors.text_strong)
                                .child(title),
                        )
                        .child(
                            div()
                                .max_w_full()
                                .typeset(density.small)
                                .text_color(colors.text_muted)
                                .child(ErrorText(detail)),
                        )
                        .children(retry.map(|retry| div().mt_1().child(retry))),
                ),
        };
        div()
            .id(self.id)
            .size_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .child(message)
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
