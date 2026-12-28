//! Read-only local-condition screen for one ordinary, non-shop completion
//! voucher from the fixed native source. No task route, item execution,
//! persistence, consumption, or authority to grant anything.

/// Facts must come from the current authenticated owner's actual inventory
/// and character read, not from a client-supplied claim or fabricated state.
/// None means the caller has not established that particular fact.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct CompletionVoucherObservation {
    pub item: u32,
    pub same_current_owner: Option<bool>,
    pub in_town: Option<bool>,
    pub level: Option<u8>,
    pub slot: Option<u16>,
    pub original_bag_position_allowed: Option<bool>,
    pub matching_slot_rows: Option<u16>,
    pub actual_matching_count: Option<u64>,
    pub slot_locked: Option<bool>,
    pub last_use_elapsed_ms: Option<i64>,
    pub original_terminal_already_completed: Option<bool>,
    pub original_equipment_slot_already_open: Option<bool>,
}

/// Only a local screen result. Even when the observed conditions match,
/// execution would require an independently authorized service and current
/// physical compare-and-save. This module has no such operation.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CompletionVoucherCondition {
    Unsupported,
    IncompleteObservation,
    Blocked,
    LocalConditionsMatch,
}

/// Fixed source CompletionTickets.Pvf.cs, GameServer.GrowthTickets.cs and
/// CharStore.CompletionTickets.cs. Scope is solely the ordinary 10158900
/// voucher. Other tickets, awakening, products and monthly offers keep their
/// separate, unsupported here, rules. No task IDs or completion routes are
/// returned, and this screen is not hooked to the native host.
pub fn observe_completion_voucher(
    facts: &CompletionVoucherObservation,
) -> CompletionVoucherCondition {
    use CompletionVoucherCondition::*;
    if facts.item != 10158900 {
        return Unsupported;
    }
    if facts.same_current_owner == Some(false)
        || facts.in_town == Some(false)
        || facts.level.is_some_and(|level| level < 90)
        || facts.slot.is_some_and(|slot| slot < 3)
        || facts.original_bag_position_allowed == Some(false)
        || facts.matching_slot_rows.is_some_and(|rows| rows != 1)
        || facts.actual_matching_count == Some(0)
        || facts.slot_locked == Some(true)
        || facts
            .last_use_elapsed_ms
            .is_some_and(|elapsed| elapsed < 1000)
        || facts.original_terminal_already_completed == Some(true)
        || facts.original_equipment_slot_already_open == Some(true)
    {
        return Blocked;
    }
    if facts.same_current_owner.is_none()
        || facts.in_town.is_none()
        || facts.level.is_none()
        || facts.slot.is_none()
        || facts.original_bag_position_allowed.is_none()
        || facts.matching_slot_rows.is_none()
        || facts.actual_matching_count.is_none()
        || facts.slot_locked.is_none()
        || facts.last_use_elapsed_ms.is_none()
        || facts.original_terminal_already_completed.is_none()
        || facts.original_equipment_slot_already_open.is_none()
    {
        return IncompleteObservation;
    }
    LocalConditionsMatch
}

#[cfg(test)]
mod completion_voucher_observation_tests {
    use super::*;

    #[test]
    fn missing_observation_is_not_assumed_and_unknown_items_stay_unsupported() {
        assert_eq!(
            observe_completion_voucher(&CompletionVoucherObservation::default()),
            CompletionVoucherCondition::Unsupported
        );
        let incomplete = CompletionVoucherObservation {
            item: 10158900,
            ..CompletionVoucherObservation::default()
        };
        assert_eq!(
            observe_completion_voucher(&incomplete),
            CompletionVoucherCondition::IncompleteObservation
        );
    }

    #[test]
    fn detached_boundaries_match_only_the_local_screen() {
        // Numerical/boolean contract inputs, not a role, inventory, or
        // proof of actual voucher eligibility. No service can execute this.
        let observed = CompletionVoucherObservation {
            item: 10158900,
            same_current_owner: Some(true),
            in_town: Some(true),
            level: Some(90),
            slot: Some(3),
            original_bag_position_allowed: Some(true),
            matching_slot_rows: Some(1),
            actual_matching_count: Some(1),
            slot_locked: Some(false),
            last_use_elapsed_ms: Some(1000),
            original_terminal_already_completed: Some(false),
            original_equipment_slot_already_open: Some(false),
        };
        assert_eq!(
            observe_completion_voucher(&observed),
            CompletionVoucherCondition::LocalConditionsMatch
        );
        assert_eq!(
            observe_completion_voucher(&CompletionVoucherObservation {
                original_equipment_slot_already_open: None,
                ..observed
            }),
            CompletionVoucherCondition::IncompleteObservation
        );
    }

    #[test]
    fn each_explicit_negative_fact_blocks_even_when_other_facts_are_absent() {
        // Detached negative input observations only, not a character,
        // inventory, qualification, usable voucher, or a completed task.
        let empty = CompletionVoucherObservation {
            item: 10158900,
            ..CompletionVoucherObservation::default()
        };
        for facts in [
            CompletionVoucherObservation {
                same_current_owner: Some(false),
                ..empty
            },
            CompletionVoucherObservation {
                in_town: Some(false),
                ..empty
            },
            CompletionVoucherObservation {
                level: Some(89),
                ..empty
            },
            CompletionVoucherObservation {
                slot: Some(2),
                ..empty
            },
            CompletionVoucherObservation {
                original_bag_position_allowed: Some(false),
                ..empty
            },
            CompletionVoucherObservation {
                matching_slot_rows: Some(0),
                ..empty
            },
            CompletionVoucherObservation {
                matching_slot_rows: Some(2),
                ..empty
            },
            CompletionVoucherObservation {
                actual_matching_count: Some(0),
                ..empty
            },
            CompletionVoucherObservation {
                slot_locked: Some(true),
                ..empty
            },
            CompletionVoucherObservation {
                last_use_elapsed_ms: Some(-1),
                ..empty
            },
            CompletionVoucherObservation {
                last_use_elapsed_ms: Some(999),
                ..empty
            },
            CompletionVoucherObservation {
                original_terminal_already_completed: Some(true),
                ..empty
            },
            CompletionVoucherObservation {
                original_equipment_slot_already_open: Some(true),
                ..empty
            },
        ] {
            assert_eq!(
                observe_completion_voucher(&facts),
                CompletionVoucherCondition::Blocked
            );
        }
    }
}
