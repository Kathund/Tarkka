use gpui::{AnyElement, Context, Render, TestAppContext};
use theme::DensityPreset;

use super::*;
use crate::{Button, ConfirmButton};

type WithLast = fn(TitleBar) -> TitleBar;

/// The bar as wide as its window, zoomed, with what `with_last` puts at its right end.
struct Zoomed {
    zoom: f32,
    with_last: WithLast,
}

impl Render for Zoomed {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        window.set_rem_size(px(16. * self.zoom));
        div()
            .size_full()
            .debug_selector(|| "window".into())
            .child((self.with_last)(TitleBar::new(None)))
    }
}

fn last(element: impl IntoElement) -> AnyElement {
    div()
        .debug_selector(|| "last".into())
        .child(element)
        .into_any_element()
}

#[gpui::test]
fn the_last_button_is_as_far_from_the_side_as_from_the_top(cx: &mut TestAppContext) {
    cx.update(theme::init);
    let lasts: [(&str, &str, WithLast); 3] = [
        ("the badge", "badge:1:0", |bar| bar.notices(1, 0, false)),
        ("Abort", "last", |bar| {
            let abort = ConfirmButton::new("abort", IconName::Undo2, "Abort merge?");
            bar.trailing(last(abort.bordered()))
        }),
        ("Keep stash", "last", |bar| {
            bar.trailing(last(Button::new("keep", "Keep stash").small()))
        }),
    ];
    for preset in [DensityPreset::Calm, DensityPreset::Dense] {
        cx.update(|cx| cx.set_global(preset.density()));
        for zoom in [1., 1.25, 2.] {
            for (name, selector, with_last) in lasts {
                let (_, cx) = cx.add_window_view(|_, _| Zoomed { zoom, with_last });
                let window = cx.debug_bounds("window").expect("the window is drawn");
                let last = cx.debug_bounds(selector).expect("the button is drawn");
                let (top, side) = (last.top() - window.top(), window.right() - last.right());
                // Each is rounded to a pixel of its own.
                assert!(
                    (top - side).abs() <= px(1.),
                    "{name} in {preset:?} at {zoom}: {top} from the top, {side} from the side"
                );
            }
        }
    }
}
