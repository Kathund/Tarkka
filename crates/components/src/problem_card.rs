//! A card in place of what couldn't be read: why, then a row for each way to solve it.

use gpui::{App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, Dp, IconSize, Typeset, dp};

use crate::{
    Button, ButtonStyle, CopyButton, Icon, IconName, Spinner, child_id, error_text::ErrorText,
};

const WIDEST: Dp = dp(640.);
/// The narrowest text gets beside a button. In less room the button goes under it.
const TEXT: Dp = dp(200.);

#[derive(IntoElement)]
pub struct ProblemCard {
    id: ElementId,
    title: SharedString,
    detail: Option<SharedString>,
    error: Option<SharedString>,
    retry: Option<Button>,
    ways: Vec<Way>,
    note: Option<SharedString>,
    narrow: bool,
}

impl ProblemCard {
    pub fn new(id: impl Into<ElementId>, title: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
            error: None,
            retry: None,
            ways: Vec::new(),
            note: None,
            narrow: false,
        }
    }

    pub fn detail(mut self, detail: impl Into<SharedString>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Shows what a program said went wrong, word for word.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Adds Try again, which calls `handler`.
    pub fn on_retry(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let retry = Button::new(child_id(&self.id, "retry"), "Try again")
            .icon(IconName::RefreshCw)
            .style(ButtonStyle::Outline)
            .on_click(handler);
        self.retry = Some(retry);
        self
    }

    pub fn way(mut self, way: Way) -> Self {
        self.ways.push(way);
        self
    }

    /// Goes under the card, for a way that has nothing to click.
    pub fn note(mut self, note: impl Into<SharedString>) -> Self {
        self.note = Some(note.into());
        self
    }

    /// Leaves out its icons and most of the space around things, for where a word hardly fits.
    pub fn narrow(mut self, narrow: bool) -> Self {
        self.narrow = narrow;
        self
    }
}

/// One way to solve a [`ProblemCard`]'s problem.
pub struct Way {
    icon: IconName,
    name: SharedString,
    status: SharedString,
    busy: bool,
    command: Option<SharedString>,
    button: Option<Button>,
}

impl Way {
    /// `status` is where it stands, such as "Not installed".
    pub fn new(
        icon: IconName,
        name: impl Into<SharedString>,
        status: impl Into<SharedString>,
    ) -> Self {
        Self {
            icon,
            name: name.into(),
            status: status.into(),
            busy: false,
            command: None,
            button: None,
        }
    }

    /// Shows a spinner in place of its icon.
    pub fn busy(mut self) -> Self {
        self.busy = true;
        self
    }

    /// Shows the command it runs, with a button that copies it.
    pub fn command(mut self, command: impl Into<SharedString>) -> Self {
        self.command = Some(command.into());
        self
    }

    pub fn button(mut self, button: Button) -> Self {
        self.button = Some(button);
        self
    }

    fn draw(self, id: ElementId, narrow: bool, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let density = cx.density();
        let command = self.command.map(|command| {
            let selector = format!("command:{command}");
            div()
                .debug_selector(|| selector)
                .flex()
                .items_center()
                .gap_1()
                .min_w_0()
                .font_family(theme.fonts.code.clone())
                .typeset(density.small)
                .text_color(colors.text_muted)
                .child(div().min_w_0().child(command.clone()))
                .child(CopyButton::new(child_id(&id, "copy"), command).with_tooltip())
        });
        let icon = match self.busy {
            true => Spinner::new(child_id(&id, "busy"))
                .size(IconSize::Medium)
                .into_any_element(),
            false => Icon::new(self.icon)
                .size(IconSize::Medium)
                .color(colors.text_muted)
                .into_any_element(),
        };
        let named = div()
            .flex()
            .items_center()
            .gap_3()
            .flex_grow(1.)
            .flex_basis(TEXT)
            .min_w_0()
            .when(!narrow, |named| named.child(div().flex_none().child(icon)))
            .child(
                div()
                    .min_w_0()
                    .child(
                        div()
                            .typeset(density.body)
                            .text_color(colors.text_strong)
                            .child(self.name),
                    )
                    .child(
                        div()
                            .typeset(density.small)
                            .text_color(colors.text_muted)
                            .child(self.status),
                    ),
            );
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x_3()
            .gap_y_2()
            .when_else(narrow, |way| way.p_2(), |way| way.px_4().py(dp(11.)))
            .border_t_1()
            .border_color(colors.border_subtle)
            .child(named)
            .children(command)
            .children(self.button.map(|button| button.narrow(narrow)))
    }
}

impl RenderOnce for ProblemCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let narrow = self.narrow;
        let colors = &cx.theme().colors;
        let density = cx.density();
        let muted = |text: SharedString| {
            div()
                .typeset(density.body)
                .text_color(colors.text_muted)
                .child(text)
        };
        let error = self.error.map(|error| {
            div()
                .mt_1p5()
                .px_3()
                .py_2()
                .rounded(density.radius_md)
                .border_1()
                .border_color(colors.border_subtle)
                .text_color(colors.text_muted)
                .child(ErrorText(error))
        });
        let why = div()
            .flex_grow(1.)
            .flex_basis(TEXT)
            .min_w_0()
            .child(
                div()
                    .typeset(density.title)
                    .text_color(colors.text_strong)
                    .child(self.title),
            )
            .children(self.detail.map(muted))
            .children(error);
        let id = self.id.clone();
        let ways = self.ways.into_iter().enumerate();
        let ways = ways.map(|(at, way)| way.draw(child_id(&id, format!("way-{at}")), narrow, cx));
        let card = div()
            .rounded(density.radius_lg)
            .border_1()
            .border_color(colors.border)
            .bg(colors.surface_panel)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_start()
                    .gap_3()
                    .when_else(narrow, |top| top.p_2(), |top| top.p_4())
                    .child(why)
                    .children(self.retry.map(|retry| retry.narrow(narrow))),
            )
            .children(ways);
        div()
            .id(self.id)
            .flex()
            .flex_col()
            .gap_2()
            .w_full()
            .max_w(WIDEST)
            .child(card)
            .children(self.note.map(|note| {
                div()
                    .typeset(density.small)
                    .text_color(colors.text_faint)
                    .child(note)
            }))
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
