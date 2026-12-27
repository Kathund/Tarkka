//! The row of a card that stands for its resolved threads, and shows them when it's clicked.

use gpui::{App, ElementId, Window, prelude::*};
use theme::ActiveTheme;

use super::row::head;
use crate::{Callback, IconName, OnClick as _, callback};

#[derive(IntoElement)]
pub struct ResolvedRow {
    id: ElementId,
    count: usize,
    open: bool,
    on_click: Callback<()>,
}

impl ResolvedRow {
    pub fn new(
        id: impl Into<ElementId>,
        count: usize,
        open: bool,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            count,
            open,
            on_click: callback(on_click),
        }
    }
}

impl RenderOnce for ResolvedRow {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let icon = match self.open {
            true => IconName::ChevronDown,
            false => IconName::Check,
        };
        head(self.id, icon, cx)
            .debug_selector(|| "resolved-row".into())
            .text_color(colors.text_faint)
            .hover(|row| row.bg(colors.surface_hover))
            .on_click_callback(Some(self.on_click))
            .child(format!("{} resolved", self.count))
    }
}
