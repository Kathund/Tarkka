use gpui::prelude::*;

use super::CopyButton;

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("copy_button", "gallery", || {
            crate::Gallery::new("Copy button")
                .section(
                    "Sizes",
                    [
                        (
                            "Its own",
                            CopyButton::new("own", "git fetch").into_any_element(),
                        ),
                        (
                            "In a notice",
                            CopyButton::new("notice", "git fetch")
                                .look(|button| {
                                    button
                                        .size(theme::dp(20.))
                                        .color(|colors| colors.text_faint)
                                })
                                .into_any_element(),
                        ),
                    ],
                )
                .into_any_element()
        })
        .size(400., 180.),
    ]
}
