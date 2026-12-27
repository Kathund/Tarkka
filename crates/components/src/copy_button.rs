//! An icon button that copies some text, and says so for a moment.

use gpui::{App, ClipboardItem, ElementId, SharedString, Window, div, prelude::*};

use crate::{COPIED_FOR, IconButton, IconName, Tone, child_id};

#[derive(IntoElement)]
pub struct CopyButton {
    id: ElementId,
    text: SharedString,
    look: fn(IconButton) -> IconButton,
    tooltip: bool,
}

impl CopyButton {
    /// Made for a raised surface.
    pub fn new(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            look: |button| button,
            tooltip: false,
        }
    }

    /// Changes how the button looks, such as its size.
    pub fn look(mut self, look: fn(IconButton) -> IconButton) -> Self {
        self.look = look;
        self
    }

    /// Names it while the pointer rests on it.
    pub fn with_tooltip(mut self) -> Self {
        self.tooltip = true;
        self
    }
}

impl RenderOnce for CopyButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let copied = window.use_keyed_state(child_id(&self.id, "copied"), cx, |_, _| None);
        let done = copied.read(cx).is_some();
        let button = (self.look)(IconButton::new(self.id, IconName::Copy).on_raised())
            .outcome(if done { Tone::Success } else { Tone::Neutral })
            .when(self.tooltip, |button| {
                button.tooltip(if done { "Copied" } else { "Copy" })
            })
            .on_click(move |_, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(self.text.to_string()));
                copied.update(cx, |copied, cx| {
                    // Replacing the last one keeps its end from cutting this one short.
                    *copied = Some(cx.spawn(async move |copied, cx| {
                        cx.background_executor().timer(COPIED_FOR).await;
                        copied
                            .update(cx, |copied, cx| {
                                *copied = None;
                                cx.notify();
                            })
                            .ok();
                    }));
                    cx.notify();
                });
            });
        div().debug_selector(|| "copy".into()).child(button)
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
