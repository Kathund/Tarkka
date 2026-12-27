//! How a pull request's reviews are marked.

use components::ReviewMark;
use model::Verdict;

pub(crate) fn mark(verdict: Verdict) -> ReviewMark {
    match verdict {
        Verdict::Approved => ReviewMark::Approved,
        Verdict::ChangesRequested => ReviewMark::ChangesRequested,
        Verdict::Commented => ReviewMark::Commented,
        Verdict::Dismissed => ReviewMark::Dismissed,
    }
}
