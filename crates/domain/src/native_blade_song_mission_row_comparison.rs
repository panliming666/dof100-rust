//! A023 fixed fd72 detached mission-row normalization comparison.
//! CharStore.BladeSong.cs NormalizeBladeSong canonicalizes exactly 100
//! existing observed rows, retaining maximum nonnegative progress and
//! OR of existing flags for duplicate IDs. This module does not create
//! or return rows, claim rights, member data, dates or persistence.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ObservedMissionRow {
    pub id: i32,
    pub progress: i32,
    pub claimed: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum ObservedPriorRows<'a> {
    KnownNullList,
    Rows(&'a [Option<ObservedMissionRow>]),
    Unavailable,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MissionRowComparison {
    UnknownObservation,
    Different,
    MatchesSourceNormalization,
}

/// Only compare two independently observed list shapes. Matching is not
/// proof of a member, a completed objective, an evaluation or a claim.
/// The expected normalized fields are internal scalars, never emitted.
pub fn compare_observed_normalization(
    before: ObservedPriorRows<'_>,
    after: Option<&[ObservedMissionRow]>,
) -> MissionRowComparison {
    use MissionRowComparison::*;
    let rows = match before {
        ObservedPriorRows::KnownNullList => &[][..],
        ObservedPriorRows::Rows(rows) => rows,
        ObservedPriorRows::Unavailable => return UnknownObservation,
    };
    let Some(after) = after else {
        return UnknownObservation;
    };
    if after.len() != 100 {
        return Different;
    }
    for (id, observed) in after.iter().enumerate() {
        let id = id as i32;
        let (progress, claimed) = rows
            .iter()
            .flatten()
            .filter(|row| row.id == id)
            .fold((0, false), |(progress, claimed), row| {
                (progress.max(row.progress), claimed || row.claimed)
            });
        if (observed.id, observed.progress, observed.claimed) != (id, progress, claimed) {
            return Different;
        }
    }
    MatchesSourceNormalization
}

#[cfg(test)]
mod tests {
    use super::*;
    use MissionRowComparison::*;

    fn row(id: i32, progress: i32, claimed: bool) -> ObservedMissionRow {
        ObservedMissionRow {
            id,
            progress,
            claimed,
        }
    }

    fn detached_empty() -> Vec<ObservedMissionRow> {
        (0..100).map(|id| row(id, 0, false)).collect()
    }

    #[test]
    fn observed_null_or_empty_list_has_original_canonical_fields() {
        let observed = detached_empty();
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::KnownNullList, Some(&observed)),
            MatchesSourceNormalization
        );
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&[]), Some(&observed)),
            MatchesSourceNormalization
        );
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&[]), Some(&observed[..99])),
            Different
        );
    }

    #[test]
    fn duplicate_max_nonnegative_and_existing_flag_or_are_not_new_facts() {
        let before = [
            Some(row(7, -3, true)),
            Some(row(7, 5, false)),
            Some(row(7, 3, false)),
            Some(row(8, -1, false)),
            Some(row(99, i32::MAX, false)),
            Some(row(99, i32::MIN, true)),
            Some(row(-1, 10, true)),
            Some(row(100, 10, true)),
            None,
        ];
        let mut observed = detached_empty();
        observed[7] = row(7, 5, true);
        observed[99] = row(99, i32::MAX, true);
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&before), Some(&observed)),
            MatchesSourceNormalization
        );
        // Detached comparison rejects clearing existing claim markers or
        // manufacturing progress from invalid IDs.
        let mut wrong = observed.clone();
        wrong[7].claimed = false;
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&before), Some(&wrong)),
            Different
        );
        wrong = observed.clone();
        wrong[8].progress = 1;
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&before), Some(&wrong)),
            Different
        );
        wrong = observed.clone();
        wrong.swap(7, 8);
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&before), Some(&wrong)),
            Different
        );
        wrong = observed;
        wrong[99].progress = 1;
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Rows(&before), Some(&wrong)),
            Different
        );
    }

    #[test]
    fn unavailable_is_not_an_empty_member_or_normalized_record() {
        let observed = detached_empty();
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::Unavailable, Some(&observed)),
            UnknownObservation
        );
        assert_eq!(
            compare_observed_normalization(ObservedPriorRows::KnownNullList, None),
            UnknownObservation
        );
    }
}
