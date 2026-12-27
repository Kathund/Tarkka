//! The dialog that warns before something that's hard to take back: what's about to happen, why
//! to think twice, and the answers.

use gpui::{App, ElementId, ScrollHandle, SharedString, Window, canvas, div, prelude::*};
use theme::{ActiveTheme, HAIRLINE, Typeset, dp};

use crate::{
    Button, ButtonStyle, Callback, FadeText, IconName, callback, child_id,
    dialog::dialog,
    fade_text::{Edge, paint_fade},
};

/// How tall the list of files gets before it scrolls.
const MOST_ROWS: f32 = 6.9;

/// Files a dialog asks about that are in one place.
pub struct DialogFiles {
    /// Named above them, unless it's the one the window shows.
    pub place: Option<SharedString>,
    /// Each one's name and the folder it's in.
    pub files: Vec<(SharedString, SharedString)>,
}

#[derive(IntoElement)]
pub struct WarningDialog {
    id: ElementId,
    title: SharedString,
    subject: SharedString,
    files: Vec<DialogFiles>,
    text: SharedString,
    confirm: SharedString,
    cancel_keys: Option<SharedString>,
    on_confirm: Option<Callback<()>>,
    on_cancel: Option<Callback<()>>,
    apart: Option<(&'static str, ButtonStyle, Callback<()>)>,
}

impl WarningDialog {
    /// Asks `title` about `subject`, which shows in the code font, and says why in `text`. Either
    /// can be empty. The button that goes ahead says `confirm`.
    pub fn new(
        id: impl Into<ElementId>,
        title: impl Into<SharedString>,
        subject: impl Into<SharedString>,
        text: impl Into<SharedString>,
        confirm: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            subject: subject.into(),
            files: Vec::new(),
            text: text.into(),
            confirm: confirm.into(),
            cancel_keys: None,
            on_confirm: None,
            on_cancel: None,
            apart: None,
        }
    }

    /// Lists what it's about when that's several files, in place of a subject. A long list scrolls.
    pub fn files(mut self, files: Vec<DialogFiles>) -> Self {
        self.files = files;
        self
    }

    /// The keys that cancel, shown on Cancel.
    pub fn cancel_keys(mut self, keys: Option<SharedString>) -> Self {
        self.cancel_keys = keys;
        self
    }

    pub fn on_confirm(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_confirm = Some(callback(handler));
        self
    }

    pub fn on_cancel(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_cancel = Some(callback(handler));
        self
    }

    /// A third answer, which loses work, such as Don't save. It sits apart at the left, in red.
    pub fn on_discard(
        mut self,
        label: &'static str,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.apart = Some((label, ButtonStyle::Danger, callback(handler)));
        self
    }

    /// A third answer that goes ahead another way and loses nothing. It sits apart at the left.
    pub fn on_other(
        mut self,
        label: &'static str,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.apart = Some((label, ButtonStyle::Secondary, callback(handler)));
        self
    }
}

impl RenderOnce for WarningDialog {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let scroll =
            window.use_keyed_state(child_id(&self.id, "scroll"), cx, |_, _| ScrollHandle::new());
        let scroll = scroll.read(cx).clone();
        let colors = &cx.theme().colors;
        let density = cx.density();
        let cancel = Button::new(child_id(&self.id, "cancel"), "Cancel");
        let cancel = match self.cancel_keys {
            Some(keys) => cancel.shortcut(keys),
            None => cancel,
        };
        let cancel = match self.on_cancel {
            Some(handler) => cancel.on_click(move |window, cx| handler((), window, cx)),
            None => cancel,
        };
        // Outlined, so going ahead is no louder than cancelling.
        let confirm =
            Button::new(child_id(&self.id, "confirm"), self.confirm).style(ButtonStyle::Outline);
        let confirm = match self.on_confirm {
            Some(handler) => confirm.on_click(move |window, cx| handler((), window, cx)),
            None => confirm,
        };
        let apart = self.apart.map(|(label, style, handler)| {
            Button::new(child_id(&self.id, "apart"), label)
                .style(style)
                .on_click(move |window, cx| handler((), window, cx))
        });
        let row_height = density.small.line_height + dp(6.);
        let row = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .h(row_height)
                .px_3()
        };
        let list = (!self.files.is_empty()).then(|| {
            let rows = self
                .files
                .into_iter()
                .flat_map(|DialogFiles { place, files }| {
                    let place = place.map(|place| row().text_color(colors.text_faint).child(place));
                    let files = files.into_iter().map(|(name, folder)| {
                        row()
                            .font_family(cx.theme().fonts.code.clone())
                            .child(div().flex_none().text_color(colors.text).child(name))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(colors.text_faint)
                                    .child(FadeText::new(folder, |colors| colors.surface_app)),
                            )
                    });
                    place.into_iter().chain(files).collect::<Vec<_>>()
                });
            let background = colors.surface_app;
            let fade = {
                let scroll = scroll.clone();
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, _| {
                        // Less than a pixel is a rounding error.
                        if scroll.offset().y > HAIRLINE - scroll.max_offset().y {
                            paint_fade(bounds, Edge::Bottom, background, window);
                        }
                    },
                )
            };
            div()
                .flex()
                .flex_col()
                .min_h_0()
                .gap_2()
                .child(
                    div()
                        .flex_none()
                        .typeset(density.small)
                        .text_color(colors.text_muted)
                        .child("Affected files:"),
                )
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .min_h(row_height * 2.)
                        .rounded(density.radius_md)
                        .border_1()
                        .border_color(colors.border_subtle)
                        .bg(background)
                        .overflow_hidden()
                        .child(
                            div()
                                .id(child_id(&self.id, "files"))
                                .flex()
                                .flex_col()
                                .min_h_0()
                                .py_1()
                                .max_h(row_height * MOST_ROWS)
                                .overflow_y_scroll()
                                .track_scroll(&scroll)
                                .typeset(density.small)
                                .children(rows),
                        )
                        .child(fade.absolute().inset_0()),
                )
        });
        let warning = |colors: &theme::ThemeColors| colors.diff_modified;
        let icon = IconName::TriangleAlert;
        dialog(self.id, icon, warning, self.title, self.subject, cx)
            .children(list)
            .children((!self.text.is_empty()).then(|| {
                div()
                    .flex_none()
                    .typeset(density.small)
                    .text_color(colors.text_muted)
                    .child(self.text)
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .justify_end()
                    .gap_2()
                    .child(div().flex().flex_1().children(apart))
                    .child(cancel)
                    .child(
                        div()
                            .debug_selector(|| "confirm-warning".into())
                            .child(confirm),
                    ),
            )
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
