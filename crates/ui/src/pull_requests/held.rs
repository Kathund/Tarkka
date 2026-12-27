//! Keeps the rows in sight where they are while others come and go above them.

use std::mem;

use components::SmoothScroll;
use gpui::Pixels;

use super::row::RowId;

/// The rows a list last drew, each with how far its top is from the list's.
#[derive(Default)]
pub(super) struct Held(Vec<(RowId, Pixels)>);

impl Held {
    /// Scrolls so that the row under the pointer stays where it is once `rows` are drawn, or else
    /// the first whole one in sight. With `top_stays`, a list at its very top stays there instead
    /// and shows what comes in first.
    pub fn hold(
        &mut self,
        rows: Vec<(RowId, Pixels)>,
        pointed_at: Option<RowId>,
        top_stays: bool,
        glide: &SmoothScroll,
    ) {
        if rows == self.0 {
            return;
        }
        let drawn = mem::replace(&mut self.0, rows);
        let handle = glide.handle();
        let top = -handle.offset().y;
        if top_stays && top == Pixels::ZERO {
            return;
        }
        let bottom = top + handle.bounds().size.height;
        let mut in_sight: Vec<_> = (drawn.into_iter())
            .skip_while(|(_, at)| *at < top)
            .take_while(|(_, at)| *at < bottom)
            .collect();
        in_sight.sort_by_key(|(row, _)| Some(*row) != pointed_at);
        let moved = in_sight.into_iter().find_map(|(row, was)| {
            let (_, at) = self.0.iter().find(|(other, _)| *other == row)?;
            Some(*at - was)
        });
        if let Some(moved) = moved {
            glide.shift(-moved);
        }
    }

    pub fn forget(&mut self) {
        self.0.clear();
    }
}
