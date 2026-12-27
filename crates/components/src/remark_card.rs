//! What someone said about a pull request as a whole: a comment, or what they wrote in a review.

use gpui::{AnyElement, App, ElementId, Pixels, SharedString, Window, div, prelude::*};
use theme::{ActiveTheme, Typeset, dp};

use crate::{
    Avatar, Callback, Part, ReviewMark, Said, callback, child_id,
    comment_card::{BORDER, PADDING_X, PADDING_Y, frame},
    comment_text::{BESIDE, SaidInFull},
};

#[derive(IntoElement)]
pub struct RemarkCard {
    id: ElementId,
    said: Said,
    age: SharedString,
    width: Pixels,
    review: Option<ReviewMark>,
    folded: bool,
    under: Option<AnyElement>,
    on_click: Option<Callback<()>>,
    on_turn: Option<Callback<Part>>,
}

impl RemarkCard {
    /// A card `width` wide.
    pub fn new(
        id: impl Into<ElementId>,
        said: Said,
        age: impl Into<SharedString>,
        width: Pixels,
    ) -> Self {
        Self {
            id: id.into(),
            said,
            age: age.into(),
            width,
            review: None,
            folded: false,
            under: None,
            on_click: None,
            on_turn: None,
        }
    }

    /// Says that it's from a review, and how that left the pull request.
    pub fn review(mut self, mark: Option<ReviewMark>) -> Self {
        self.review = mark;
        self
    }

    /// Shows only the start of it, on one line.
    pub fn folded(mut self, folded: bool) -> Self {
        self.folded = folded;
        self
    }

    /// Goes under what was said, unless it's folded.
    pub fn under(mut self, under: impl IntoElement) -> Self {
        self.under = Some(under.into_any_element());
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(callback(handler));
        self
    }

    /// Called with a part of it that was clicked.
    pub fn on_turn(mut self, handler: impl Fn(Part, &mut Window, &mut App) + 'static) -> Self {
        self.on_turn = Some(std::rc::Rc::new(handler));
        self
    }
}

impl RenderOnce for RemarkCard {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let small = cx.density().small;
        let review = self.review.map(|mark| {
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap_1p5()
                .typeset(small)
                .text_color(colors.text_muted)
                .child(mark.icon(colors))
                .child(mark.deed())
        });
        let age = div()
            .flex_none()
            .typeset(small)
            .text_color(colors.text_faint)
            .child(self.age);
        let card = frame(self.id.clone(), self.on_click, cx)
            .debug_selector(|| "remark".into())
            .typeset(cx.density().body)
            .text_color(colors.text);
        let id = child_id(&self.id, "said");
        if self.folded {
            let brief = self.said.brief(id, true, |colors| colors.surface_app, cx);
            return card.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px(PADDING_X)
                    .py(PADDING_Y)
                    .child(brief)
                    .children(review)
                    .child(age),
            );
        }
        let inside = self.width - (BORDER * 2.).to_pixels(window.rem_size());
        let said = SaidInFull::new(id, self.said, inside, (PADDING_X, PADDING_X))
            .beside(review.map(IntoElement::into_any_element))
            .after(Some(age.into_any_element()))
            .on_turn(self.on_turn);
        card.child(said).children(self.under.map(|under| {
            div()
                .flex()
                .pl(PADDING_X + Avatar::SIZE + BESIDE)
                .pr(PADDING_X)
                .pb(dp(8.))
                .child(under)
        }))
    }
}

#[cfg(feature = "mocks")]
mod mocks;
#[cfg(feature = "mocks")]
pub(crate) use mocks::mocks;
