use super::*;
use crate::fixtures::{
    as_of,
    contract::forge::{Served, fails_with},
};

crate::forge_contract!(keeps_the_forge_contract, |check| {
    let served = Served {
        remote: "github.com/ferry/ferry".into(),
        open: busy().open,
        full: discussed(),
    };
    check(&FakeForge::default(), &served);
});

#[test]
fn both_reads_fail_with_the_problem_it_is_given() {
    let forge = FakeForge::default();
    let found = forge.find(&["github.com/ferry/ferry".into()]);
    let repository = found.unwrap().expect("it's on the host");
    for problem in [
        ForgeProblem::NoToken,
        ForgeProblem::Hidden,
        ForgeProblem::RateLimited { until: as_of() },
        ForgeProblem::Offline,
    ] {
        forge.fail(Some(problem));
        fails_with(problem, &forge, &repository);
    }
}
