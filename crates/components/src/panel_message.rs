//! What a panel shows in place of its content until it's read: that it's being read, or why it
//! can't be.

use gpui::{AnyElement, App, ElementId, SharedString, Window, div, prelude::*};

use crate::{LoadingLine, Problem, child_id};

#[derive(IntoElement)]
pub struct PanelMessage {
    id: ElementId,
    says: AnyElement,
}

impl PanelMessage {
    /// `label` is such as "Reading changes".
    pub fn loading(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        let id = id.into();
        let says = LoadingLine::new(child_id(&id, "loading"), label).into_any_element();
        Self { id, says }
    }

    pub fn problem(id: impl Into<ElementId>, problem: Problem) -> Self {
        Self {
            id: id.into(),
            says: problem.into_any_element(),
        }
    }
}

impl RenderOnce for PanelMessage {
    fn render(self, _window: &mut Window, _cx: &mut App) -> impl IntoElement {
        div()
            .id(self.id)
            .size_full()
            .overflow_x_hidden()
            .overflow_y_scroll()
            .child(div().px_3().py_2().child(self.says))
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
