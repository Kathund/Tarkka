//! A command to run in a terminal, in a box with a button that copies it.

use gpui::{App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, Typeset, dp};

use crate::CopyButton;

#[derive(IntoElement)]
pub struct CommandBox {
    id: ElementId,
    command: SharedString,
}

impl CommandBox {
    pub fn new(id: impl Into<ElementId>, command: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            command: command.into(),
        }
    }
}

impl RenderOnce for CommandBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let density = cx.density();
        let selector = format!("command:{}", self.command);
        div()
            .debug_selector(|| selector)
            .flex()
            .items_center()
            .gap(dp(10.))
            .max_w_full()
            .min_h(dp(32.))
            .pl_3()
            .pr_1()
            .rounded(density.radius_md)
            .border_1()
            .border_color(theme.colors.border)
            .bg(theme.colors.surface_raised)
            .font_family(theme.fonts.code.clone())
            .typeset(density.small)
            .text_color(theme.colors.text_strong)
            .child(div().min_w_0().child(self.command.clone()))
            .child(CopyButton::new(self.id, self.command).with_tooltip())
    }
}
