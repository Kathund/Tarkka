use std::rc::Rc;

use model::{ForgeBackend as _, fixtures::FakeForge};

use super::SignIn;

impl SignIn {
    /// For a page on its own, where nothing does what it asks for.
    pub fn unanswered() -> Self {
        Self::new(Rc::new(|_, _, _| {}), FakeForge::default().sign_in())
    }
}
