//! Read-only accounting of observed outcomes in one source adventure-mail queue.
//!
//! Fixed C# fd72, GameServer.AradMail.cs (926ddcf8), FlushAdventureQueueAsync
//! and ConfirmAradMail. Applicable separately to the Arad, weekly, or title
//! queue after the original guards. Does not infer receipts, confirm a queue,
//! dispatch mail, or authorize any operation.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EntryObservation {
    InvalidSkipped,
    ExistingDurableReceipt,
    SaveCommitted,
    SaveFailed,
    NotVisited,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConfirmationObservation {
    NotAttempted,
    Succeeded,
    Failed,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct QueueObservation {
    pub invalid_skipped: usize,
    pub existing_receipts: usize,
    pub observed_new_commits: usize,
    pub observed_save_failure: bool,
    pub unvisited_suffix: usize,
    pub confirmation_candidates: usize,
    /// Known only from the independent observation of confirmation.
    pub confirmed_removed: Option<usize>,
    pub retained_pending: Option<usize>,
}

pub fn observe_adventure_queue(
    complete_ordered_outcomes: Option<&[EntryObservation]>,
    confirmation: ConfirmationObservation,
) -> Option<QueueObservation> {
    let entries = complete_ordered_outcomes?;
    let mut invalid_skipped = 0;
    let mut existing_receipts = 0;
    let mut observed_new_commits = 0;
    let mut observed_save_failure = false;
    let mut unvisited_suffix = 0;
    for &entry in entries {
        match (observed_save_failure, entry) {
            (false, EntryObservation::InvalidSkipped) => invalid_skipped += 1,
            (false, EntryObservation::ExistingDurableReceipt) => existing_receipts += 1,
            (false, EntryObservation::SaveCommitted) => observed_new_commits += 1,
            (false, EntryObservation::SaveFailed) => observed_save_failure = true,
            (true, EntryObservation::NotVisited) => unvisited_suffix += 1,
            _ => return None,
        }
    }
    let confirmation_candidates = existing_receipts + observed_new_commits;
    let confirmed_removed = match (confirmation_candidates, confirmation) {
        (0, ConfirmationObservation::NotAttempted) => Some(0),
        (0, ConfirmationObservation::Unknown) => Some(0),
        (0, _) | (_, ConfirmationObservation::NotAttempted) => return None,
        (_, ConfirmationObservation::Succeeded) => Some(confirmation_candidates),
        (_, ConfirmationObservation::Failed) => Some(0),
        (_, ConfirmationObservation::Unknown) => None,
    };
    Some(QueueObservation {
        invalid_skipped,
        existing_receipts,
        observed_new_commits,
        observed_save_failure,
        unvisited_suffix,
        confirmation_candidates,
        confirmed_removed,
        retained_pending: confirmed_removed.map(|removed| entries.len() - removed),
    })
}

#[cfg(test)]
mod tests {
    use super::{ConfirmationObservation as Confirmation, EntryObservation as Entry, *};

    #[test]
    fn original_adventure_queue_stops_at_first_save_failure() {
        let entries = [
            Entry::InvalidSkipped,
            Entry::ExistingDurableReceipt,
            Entry::SaveCommitted,
            Entry::SaveFailed,
            Entry::NotVisited,
            Entry::NotVisited,
        ];
        let result = observe_adventure_queue(Some(&entries), Confirmation::Succeeded).unwrap();
        assert_eq!(
            result,
            QueueObservation {
                invalid_skipped: 1,
                existing_receipts: 1,
                observed_new_commits: 1,
                observed_save_failure: true,
                unvisited_suffix: 2,
                confirmation_candidates: 2,
                confirmed_removed: Some(2),
                retained_pending: Some(4),
            }
        );
        let failed = observe_adventure_queue(Some(&entries), Confirmation::Failed).unwrap();
        assert_eq!(failed.confirmation_candidates, 2);
        assert_eq!(failed.confirmed_removed, Some(0));
        assert_eq!(failed.retained_pending, Some(6));
    }

    #[test]
    fn existing_receipts_are_not_new_commits_and_confirmation_can_be_unknown() {
        let entries = [Entry::ExistingDurableReceipt, Entry::InvalidSkipped];
        let unknown = observe_adventure_queue(Some(&entries), Confirmation::Unknown).unwrap();
        assert_eq!(unknown.existing_receipts, 1);
        assert_eq!(unknown.observed_new_commits, 0);
        assert_eq!(unknown.confirmed_removed, None);
        assert_eq!(unknown.retained_pending, None);
        let confirmed = observe_adventure_queue(Some(&entries), Confirmation::Succeeded).unwrap();
        assert_eq!(confirmed.confirmed_removed, Some(1));
        assert_eq!(confirmed.retained_pending, Some(1));
    }

    #[test]
    fn empty_invalid_or_first_failure_does_not_have_confirmation_candidates() {
        for entries in [
            &[][..],
            &[Entry::InvalidSkipped][..],
            &[Entry::SaveFailed, Entry::NotVisited][..],
        ] {
            let result =
                observe_adventure_queue(Some(entries), Confirmation::NotAttempted).unwrap();
            assert_eq!(result.confirmation_candidates, 0);
            assert_eq!(result.confirmed_removed, Some(0));
            assert_eq!(result.retained_pending, Some(entries.len()));
        }
    }

    #[test]
    fn incomplete_or_contradictory_observations_do_not_infer_a_result() {
        assert_eq!(observe_adventure_queue(None, Confirmation::Unknown), None);
        for entries in [
            &[Entry::NotVisited][..],
            &[Entry::SaveFailed, Entry::SaveCommitted][..],
            &[Entry::SaveFailed, Entry::SaveFailed][..],
        ] {
            assert_eq!(
                observe_adventure_queue(Some(entries), Confirmation::Unknown),
                None
            );
        }
        assert_eq!(
            observe_adventure_queue(Some(&[]), Confirmation::Succeeded),
            None
        );
        assert_eq!(
            observe_adventure_queue(Some(&[Entry::SaveCommitted]), Confirmation::NotAttempted),
            None
        );
    }
}
