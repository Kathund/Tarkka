//! The way back to where a page was opened from: an arrow, that place's name and the key for it.

use gpui::{App, ElementId, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, ColorRole, Dp, IconSize, Typeset, dp};

use crate::{
    Callback, ClosingKbd, FadeText, Icon, IconName, OnClick as _, callback, child_id,
    hover::{TracksHover as _, hover_state},
};

/// The widest a place's name gets.
const PLACE: Dp = dp(240.);

/// Fades the place's name out where there's little room.
#[derive(IntoElement)]
pub struct BackButton {
    id: ElementId,
    place: SharedString,
    keys: Option<SharedString>,
    keys_closed: bool,
    on_click: Option<Callback<()>>,
}

impl BackButton {
    pub fn new(id: impl Into<ElementId>, place: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            place: place.into(),
            keys: None,
            keys_closed: false,
            on_click: None,
        }
    }

    /// Hides the keys while they're `closed`, when they'd do something else.
    pub fn keys(mut self, keys: Option<SharedString>, closed: bool) -> Self {
        self.keys = keys;
        self.keys_closed = closed;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(callback(handler));
        self
    }
}

impl RenderOnce for BackButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hovered = hover_state(&self.id, window, cx);
        let background: ColorRole = match *hovered.read(cx) {
            true => |colors| colors.surface_hover,
            false => |colors| colors.surface_app,
        };
        let keys = self
            .keys
            .map(|keys| ClosingKbd::new(child_id(&self.id, "keys"), keys).closed(self.keys_closed));
        let colors = &cx.theme().colors;
        let density = cx.density();
        let place = self.place.clone();
        div()
            .id(self.id)
            .debug_selector(|| format!("back:{place}"))
            .flex()
            .items_center()
            .min_w_0()
            .h(density.row_height)
            .px_2()
            .rounded(density.radius_md)
            .bg(background(colors))
            .typeset(density.body)
            .text_color(colors.text)
            .cursor_pointer()
            .track_hover(hovered)
            .child(
                div().flex_none().mr(dp(7.)).child(
                    Icon::new(IconName::ArrowLeft)
                        .size(IconSize::Medium)
                        .color(colors.text_muted),
                ),
            )
            .child(
                div()
                    .min_w_0()
                    .max_w(PLACE)
                    .child(FadeText::new(self.place, background)),
            )
            .children(keys)
            .on_click_callback(self.on_click)
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
