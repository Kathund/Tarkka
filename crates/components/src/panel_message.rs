//! What a panel shows in place of its content until it's read: a spinner, or why it can't be read
//! and what to do about it.

use gpui::{AnyElement, App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, Dp, IconSize, Typeset, dp};

use crate::{Button, ButtonStyle, Icon, IconName, Spinner, Tone, child_id, error_text::ErrorText};

/// The widest the text runs, so it stays readable in a wide panel.
const MAX_WIDTH: Dp = dp(480.);

#[derive(IntoElement)]
pub struct PanelMessage {
    id: ElementId,
    state: State,
}

enum State {
    Loading(SharedString),
    Unread {
        /// `None` for a failure's.
        icon: Option<Icon>,
        title: SharedString,
        detail: AnyElement,
        actions: Vec<AnyElement>,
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
        let detail = ErrorText(detail.into());
        Self::unread(id, None, title, detail)
    }

    /// `icon` over `title`, such as "Sign in to GitHub", and `detail`, which says what to do.
    pub fn explained(
        id: impl Into<ElementId>,
        icon: Icon,
        title: impl Into<SharedString>,
        detail: impl Into<SharedString>,
    ) -> Self {
        Self::unread(id, Some(icon), title, detail.into())
    }

    fn unread(
        id: impl Into<ElementId>,
        icon: Option<Icon>,
        title: impl Into<SharedString>,
        detail: impl IntoElement,
    ) -> Self {
        Self {
            id: id.into(),
            state: State::Unread {
                icon,
                title: title.into(),
                detail: detail.into_any_element(),
                actions: Vec::new(),
            },
        }
    }

    /// Adds `action` to the row under the text. A spinner has none.
    pub fn action(mut self, action: impl IntoElement) -> Self {
        if let State::Unread { actions, .. } = &mut self.state {
            actions.push(action.into_any_element());
        }
        self
    }

    /// Adds Try again, which calls `handler`.
    pub fn on_retry(self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let retry = Button::new(child_id(&self.id, "retry"), "Try again")
            .icon(IconName::RefreshCw)
            .style(ButtonStyle::Outline)
            .small()
            .on_click(handler);
        self.action(retry)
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
            State::Unread {
                icon,
                title,
                detail,
                actions,
            } => message
                .children(icon.or_else(|| Tone::Error.icon(IconSize::Large, colors)))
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
                                .child(detail),
                        )
                        .when(!actions.is_empty(), |text| {
                            text.child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .mt_1()
                                    .children(actions),
                            )
                        }),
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
