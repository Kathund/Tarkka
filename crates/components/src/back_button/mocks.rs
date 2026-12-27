use gpui::IntoElement;

use super::BackButton;

pub(crate) fn mocks() -> Vec<mock::Mock> {
    vec![
        mock::Mock::component("back_button", "gallery", || {
            let long = "Ready for kiosks, from a harbor, under 50 lines";
            let back = |name: &'static str, place: &'static str, closed| {
                let back = BackButton::new(name, place).keys(Some("Esc".into()), closed);
                (name, back.into_any_element())
            };
            crate::Gallery::new("BackButton")
                .section(
                    "Places",
                    [
                        back("Short", "All open", false),
                        back("Keys do something else", "All open", true),
                        back("Too long", long, false),
                    ],
                )
                .into_any_element()
        })
        .size(800., 180.),
    ]
}
