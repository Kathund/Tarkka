//! Getting signed in to the forge: the card that says why it couldn't be read, and the commands
//! that solve it.

mod card;

use components::Callback;
use gpui::{App, Window};

pub(crate) use card::{can_try_again, title};

/// What a command gets the person.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The forge's command line tool, from the command that installs it here.
    Install(&'static str),
    SignIn,
}

impl Step {
    pub fn command(self) -> &'static str {
        match self {
            Step::Install(command) => command,
            Step::SignIn => "gh auth login",
        }
    }
}

pub(crate) struct SignIn {
    run: Callback<Step>,
}

impl SignIn {
    /// `run` runs a step in a new terminal.
    pub fn new(run: Callback<Step>) -> Self {
        Self { run }
    }

    fn runs(&self, step: Step) -> impl Fn(&mut Window, &mut App) + 'static {
        let run = self.run.clone();
        move |window, cx| run(step, window, cx)
    }
}
