//! Read-only consistency description for the original Elf Song research
//! countdown after an independently observed successful wave. No wave,
//! node identity, research state, resource, reward, or action is created.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ObservedRemainingResearch {
    Unknown,
    Absent,
    Present(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedResearchCountdown {
    /// Existing remaining count immediately before a separately observed
    /// successful wave; this input does not establish that wave's result.
    pub before_turns: Option<u32>,
    /// Both snapshots must already be observed for the same existing study.
    pub same_study: Option<bool>,
    pub after_remaining: ObservedRemainingResearch,
    pub after_done: Option<bool>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResearchCountdownDescription {
    IncompleteObservation,
    ConsistentRemainingObservation,
    ConsistentCompletionObservation,
    ContradictoryObservation,
}

/// Compare two independently supplied observations against the source
/// countdown. The source decreases an existing positive remaining count by
/// one at a successful wave; the final observed turn disappears from the
/// remaining list and appears in done. This never proposes any next state
/// or certifies a successful wave, actual completion, or eligibility.
pub fn describe_research_countdown(
    observed: ObservedResearchCountdown,
) -> ResearchCountdownDescription {
    use ObservedRemainingResearch::*;
    use ResearchCountdownDescription::*;
    if observed.same_study == Some(false) || observed.before_turns == Some(0) {
        return ContradictoryObservation;
    }
    let (Some(true), Some(before), Some(done)) = (
        observed.same_study,
        observed.before_turns,
        observed.after_done,
    ) else {
        return IncompleteObservation;
    };
    match observed.after_remaining {
        Unknown => IncompleteObservation,
        Present(after) if before > 1 && after == before - 1 && !done => {
            ConsistentRemainingObservation
        }
        Absent if before == 1 && done => ConsistentCompletionObservation,
        _ => ContradictoryObservation,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_countdown_describes_only_already_observed_adjacent_values() {
        use ObservedRemainingResearch::*;
        use ResearchCountdownDescription::*;
        let observed = |before, after, done| ObservedResearchCountdown {
            before_turns: Some(before),
            same_study: Some(true),
            after_remaining: after,
            after_done: Some(done),
        };
        for (before, after, done, expected) in [
            (3, Present(2), false, ConsistentRemainingObservation),
            (2, Present(1), false, ConsistentRemainingObservation),
            (1, Absent, true, ConsistentCompletionObservation),
            (3, Present(1), false, ContradictoryObservation),
            (2, Present(2), false, ContradictoryObservation),
            (1, Present(0), true, ContradictoryObservation),
            (2, Absent, true, ContradictoryObservation),
            (1, Absent, false, ContradictoryObservation),
            (0, Absent, true, ContradictoryObservation),
            (2, Unknown, false, IncompleteObservation),
        ] {
            assert_eq!(
                describe_research_countdown(observed(before, after, done)),
                expected
            );
        }
        let mut sample = observed(2, Present(1), false);
        sample.same_study = Some(false);
        assert_eq!(
            describe_research_countdown(sample),
            ContradictoryObservation
        );
        sample.same_study = None;
        assert_eq!(describe_research_countdown(sample), IncompleteObservation);
    }
}
