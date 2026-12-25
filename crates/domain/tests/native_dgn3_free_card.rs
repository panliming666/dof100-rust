use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_dgn3_free_card::{
        NativeDgn3CardMailObservation as Mail, NativeDgn3CardObservationCompleteness as Complete,
        NativeDgn3FreeCardObservation, NativeDgn3FreeCardObservationError as E,
        NativeDgn3FreeCardPhase as P, NativeDgn3FreeCardScope, NativeDgn3FreeCardSourceObservation,
        NativeDgn3FreeCardStateObservation, NativeDgn3FreeCardValue,
        NativeDgn3ObservedCardBagDelta,
    },
    native_story::StoryEntry,
};
use std::num::NonZeroU64;

fn nz(v: u64) -> NonZeroU64 {
    NonZeroU64::new(v).unwrap()
}

fn fixture() -> (
    NativeDgn3FreeCardSourceObservation,
    NativeDgn3FreeCardStateObservation,
) {
    // The original 158/158 isolated server oracle observed this one card;
    // it did not prove it is the only possible item or gold draw.
    let scope = NativeDgn3FreeCardScope {
        realm: NativeRealmKey::new(nz(1)),
        entry: StoryEntry {
            account: AccountId::new(1).unwrap(),
            character: CharacterId::new(1).unwrap(),
            stamp: nz(7),
        },
        map: 76126,
        entry_utc_ticks: 639337771115529329,
    };
    let reward = NativeDgn3FreeCardValue {
        item: 35903,
        gold: 1132,
    };
    let source = NativeDgn3FreeCardSourceObservation {
        scope,
        job: 9,
        raw_grow: 0,
        pre_draw_level: 5,
        reward,
        original_ordinary_card_observed: Some(true),
        base_equipment_bag_observed: Some(true),
        gold_before_clear: 0,
    };
    let state = NativeDgn3FreeCardStateObservation {
        scope,
        completeness: Complete::Complete,
        story_clear_entry: Some(scope.entry_utc_ticks),
        pending: Some(reward),
        reward_receipt: None,
        pending_mail_item: None,
        gold: 0,
        bag_delta: None,
        mail_observation: Mail::NoneObserved,
    };
    (source, state)
}

fn credited(
    source: NativeDgn3FreeCardSourceObservation,
    state: NativeDgn3FreeCardStateObservation,
) -> NativeDgn3FreeCardStateObservation {
    NativeDgn3FreeCardStateObservation {
        pending: None,
        reward_receipt: Some(true),
        gold: source.gold_before_clear + source.reward.gold,
        ..state
    }
}

fn mail(source: NativeDgn3FreeCardSourceObservation) -> Mail {
    Mail::MatchingMailObserved {
        scope: source.scope,
        item: source.reward.item,
        count: 1,
    }
}

#[test]
fn actual_c46_pending_and_c42_bag_shape_are_distinct() {
    let (source, pending) = fixture();
    let observed = NativeDgn3FreeCardObservation::observe_pending(source, pending).unwrap();
    assert_eq!(observed.source(), source);
    assert_eq!(observed.observe_state(pending), Ok(P::PendingAtClear));
    assert_ne!(source.scope.entry.stamp.get(), source.scope.entry_utc_ticks);
    let saved = NativeDgn3FreeCardStateObservation {
        bag_delta: Some(NativeDgn3ObservedCardBagDelta {
            slot: 9,
            item: 35903,
            before_count: 0,
            after_count: 1,
        }),
        ..credited(source, pending)
    };
    assert_eq!(
        observed.observe_state(saved),
        Ok(P::ObservedBagCommitted { saved_slot: 9 })
    );
    assert_eq!(
        observed.observe_state(saved),
        Ok(P::ObservedBagCommitted { saved_slot: 9 })
    );
    assert_eq!(observed.observe_state(pending), Ok(P::PendingAtClear));
    assert_eq!(
        NativeDgn3FreeCardObservation::observe_pending(source, saved),
        Err(E::InconsistentState)
    );
    assert_eq!(
        observed.observe_state(NativeDgn3FreeCardStateObservation {
            gold: saved.gold * 2,
            ..saved
        }),
        Err(E::InconsistentState)
    );
}

#[test]
fn full_mail_source_queue_and_document_are_separate_observations() {
    let (source, pending) = fixture();
    let observed = NativeDgn3FreeCardObservation::observe_pending(source, pending).unwrap();
    let saved = credited(source, pending);
    // Synthetic observations of the source branches, not real mail delivery.
    let reserved = NativeDgn3FreeCardStateObservation {
        pending_mail_item: Some(source.reward.item),
        ..saved
    };
    assert_eq!(
        observed.observe_state(reserved),
        Ok(P::ObservedFullMailPending)
    );
    let persisted_mail = NativeDgn3FreeCardStateObservation {
        mail_observation: mail(source),
        ..reserved
    };
    assert_eq!(
        observed.observe_state(persisted_mail),
        Ok(P::ObservedFullMailPending)
    );
    let delivered = NativeDgn3FreeCardStateObservation {
        pending_mail_item: None,
        ..persisted_mail
    };
    assert_eq!(
        observed.observe_state(delivered),
        Ok(P::ObservedMailDelivered)
    );
    assert_eq!(observed.observe_state(saved), Err(E::InconsistentState));
    let duplicate_bag = NativeDgn3FreeCardStateObservation {
        bag_delta: Some(NativeDgn3ObservedCardBagDelta {
            slot: 9,
            item: source.reward.item,
            before_count: 0,
            after_count: 1,
        }),
        ..delivered
    };
    assert_eq!(
        observed.observe_state(duplicate_bag),
        Err(E::InconsistentState)
    );
    assert_eq!(
        observed.observe_state(NativeDgn3FreeCardStateObservation {
            mail_observation: Mail::MatchingMailObserved {
                scope: source.scope,
                item: source.reward.item,
                count: 2,
            },
            ..delivered
        }),
        Err(E::InconsistentState)
    );
    assert_eq!(
        observed.observe_state(NativeDgn3FreeCardStateObservation {
            mail_observation: Mail::Unknown,
            ..delivered
        }),
        Err(E::Unknown)
    );
}

#[test]
fn invalid_scope_receipt_and_unknown_outcome_fail_closed() {
    let (source, pending) = fixture();
    let observed = NativeDgn3FreeCardObservation::observe_pending(source, pending).unwrap();
    for scope in [
        NativeDgn3FreeCardScope {
            realm: NativeRealmKey::new(nz(2)),
            ..source.scope
        },
        NativeDgn3FreeCardScope {
            map: 76125,
            ..source.scope
        },
        NativeDgn3FreeCardScope {
            entry_utc_ticks: source.scope.entry_utc_ticks + 1,
            ..source.scope
        },
        NativeDgn3FreeCardScope {
            entry: StoryEntry {
                character: CharacterId::new(2).unwrap(),
                ..source.scope.entry
            },
            ..source.scope
        },
    ] {
        assert_eq!(
            observed.observe_state(NativeDgn3FreeCardStateObservation { scope, ..pending }),
            Err(E::WrongScope)
        );
    }
    let wrong_entry = NativeDgn3FreeCardStateObservation {
        story_clear_entry: Some(source.scope.entry.stamp.get()),
        ..pending
    };
    assert_eq!(
        observed.observe_state(wrong_entry),
        Err(E::InconsistentState)
    );
    for (completeness, error) in [
        (Complete::Unknown, E::Unknown),
        (Complete::OutcomeUnknown, E::OutcomeUnknown),
    ] {
        assert_eq!(
            observed.observe_state(NativeDgn3FreeCardStateObservation {
                completeness,
                ..pending
            }),
            Err(error)
        );
    }
    for receipt in [Some(false), Some(true)] {
        assert_eq!(
            observed.observe_state(NativeDgn3FreeCardStateObservation {
                reward_receipt: receipt,
                ..pending
            }),
            Err(E::InconsistentState)
        );
    }
    let wrong_card = NativeDgn3FreeCardStateObservation {
        pending: Some(NativeDgn3FreeCardValue {
            item: source.reward.item + 1,
            ..source.reward
        }),
        ..pending
    };
    assert_eq!(
        observed.observe_state(wrong_card),
        Err(E::InconsistentState)
    );
}

#[test]
fn source_range_is_not_the_single_random_observation() {
    let (actual, pending) = fixture();
    for amount in [850, 1132, 1150] {
        let source = NativeDgn3FreeCardSourceObservation {
            reward: NativeDgn3FreeCardValue {
                gold: amount,
                ..actual.reward
            },
            ..actual
        };
        assert!(
            NativeDgn3FreeCardObservation::observe_pending(
                source,
                NativeDgn3FreeCardStateObservation {
                    pending: Some(source.reward),
                    ..pending
                },
            )
            .is_ok()
        );
    }
    for amount in [849, 1151] {
        let source = NativeDgn3FreeCardSourceObservation {
            reward: NativeDgn3FreeCardValue {
                gold: amount,
                ..actual.reward
            },
            ..actual
        };
        assert_eq!(
            NativeDgn3FreeCardObservation::observe_pending(source, pending),
            Err(E::UnsupportedSource)
        );
    }
    for source in [
        NativeDgn3FreeCardSourceObservation {
            original_ordinary_card_observed: None,
            ..actual
        },
        NativeDgn3FreeCardSourceObservation {
            base_equipment_bag_observed: Some(false),
            ..actual
        },
    ] {
        assert_eq!(
            NativeDgn3FreeCardObservation::observe_pending(source, pending),
            Err(E::SourceNotObserved)
        );
    }
    // The original pending C46 can exist even when a later gold credit
    // cannot fit; do not classify an overflow as a committed C42 result.
    let full_gold = NativeDgn3FreeCardSourceObservation {
        gold_before_clear: i32::MAX as u32,
        ..actual
    };
    let full_pending = NativeDgn3FreeCardStateObservation {
        gold: full_gold.gold_before_clear,
        ..pending
    };
    let observed = NativeDgn3FreeCardObservation::observe_pending(full_gold, full_pending).unwrap();
    assert_eq!(
        observed.observe_state(credited(full_gold, full_pending)),
        Err(E::InconsistentState)
    );
}
