use gpui::{div, prelude::*};
use theme::dp;

use super::PanelMessage;
use crate::Problem;

fn panel(message: PanelMessage) -> gpui::AnyElement {
    div()
        .w(dp(280.))
        .h(dp(180.))
        .child(message)
        .into_any_element()
}

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("panel_message", "gallery", || {
            let long = "`git status --porcelain=v2 -z` failed in ~/work/monorepo: fatal: unable to \
                        read tree 4b825dc642cb6eb9a060e54bf8d69288fbee4904";
            crate::Gallery::new("PanelMessage")
                .section(
                    "States",
                    [
                        (
                            "Loading",
                            panel(PanelMessage::loading("loading", "Reading changes")),
                        ),
                        (
                            "A problem",
                            panel(PanelMessage::problem(
                                "failed",
                                Problem::new("problem", "Couldn't read changes")
                                    .error(long)
                                    .on_retry(|_, _| {}),
                            )),
                        ),
                    ],
                )
                .into_any_element()
        })
        .size(660., 300.),
    ]
}
