use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    native_dgn3_free_card::{
        NativeDgn3CardMailObservation as Mail, NativeDgn3CardObservationCompleteness as Complete,
        NativeDgn3FreeCardObservation, NativeDgn3FreeCardScope,
        NativeDgn3FreeCardSourceObservation, NativeDgn3FreeCardStateObservation,
        NativeDgn3FreeCardValue, NativeDgn3ObservedCardBagDelta,
    },
    native_dgn3_manual_card::{
        NativeManualCardChoice as C, NativeManualCardDisposition as D, NativeManualCardError as E,
        NativeManualCardRound, NativeManualCardScope, NativeManualFreeOutcome as O,
        observe_native_manual_card_selection, observe_native_manual_free_outcome,
    },
    native_story::StoryEntry,
};
use std::num::NonZeroU64;
fn nz(v: u64) -> NonZeroU64 {
    NonZeroU64::new(v).unwrap()
}
fn fixture() -> (
    NativeDgn3FreeCardObservation,
    NativeDgn3FreeCardStateObservation,
    NativeManualCardRound,
) {
    // Actual C42 sample from job160065171839: card400290164 gold975,
    // tile2. Manual request/response here is synthetic source testing.
    let scope = NativeDgn3FreeCardScope {
        realm: NativeRealmKey::new(nz(1)),
        entry: StoryEntry {
            account: AccountId::new(1).unwrap(),
            character: CharacterId::new(1).unwrap(),
            stamp: nz(7),
        },
        map: 76126,
        entry_utc_ticks: 639_337_942_332_072_449,
    };
    let reward = NativeDgn3FreeCardValue {
        item: 400290164,
        gold: 975,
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
    let round = NativeManualCardRound {
        scope: NativeManualCardScope {
            card: scope,
            clear_role_revision: 55,
            current_role_revision: 55,
        },
        same_current_ordinary_solo_round: Some(true),
        dungeon_phase: Some(true),
        settlement_published: Some(true),
        card_layout_ready: Some(true),
        actual_current_role_observed: Some(true),
        free_claimed: Some(false),
        free_index: None,
        free_owner_index: None,
        complete_owner_observation: Some(true),
        no_paid_owner_observed: Some(true),
    };
    (
        NativeDgn3FreeCardObservation::observe_pending(source, state).unwrap(),
        state,
        round,
    )
}
fn saved_round(mut round: NativeManualCardRound, tile: u8) -> NativeManualCardRound {
    round.scope.current_role_revision += 1;
    round.free_claimed = Some(true);
    round.free_index = Some(tile);
    round.free_owner_index = Some(tile);
    round
}
fn saved_bag(
    card: NativeDgn3FreeCardObservation,
    state: NativeDgn3FreeCardStateObservation,
) -> NativeDgn3FreeCardStateObservation {
    let reward = card.source().reward;
    NativeDgn3FreeCardStateObservation {
        pending: None,
        reward_receipt: Some(true),
        gold: reward.gold,
        bag_delta: Some(NativeDgn3ObservedCardBagDelta {
            slot: 9,
            item: reward.item,
            before_count: 0,
            after_count: 1,
        }),
        ..state
    }
}
#[test]
fn first_intent_saved_same_tile_replay_and_different_tile_reject_without_grant() {
    let (card, pending, round) = fixture();
    let D::ObserveFirstFreeSelection(intent) =
        observe_native_manual_card_selection(round.scope, card, pending, round, C::Free(2))
            .unwrap()
    else {
        panic!("source candidate");
    };
    assert_eq!(intent.frozen_value(), card.source().reward);
    assert_eq!(intent.tile(), 2);
    assert_eq!(
        observe_native_manual_free_outcome(intent, round.scope, pending, round),
        Ok(O::ObservedDeferred)
    );
    let after = saved_round(round, 2);
    let saved = saved_bag(card, pending);
    assert_eq!(
        observe_native_manual_free_outcome(intent, after.scope, saved, after),
        Ok(O::ObservedBagCommitted { saved_slot: 9 })
    );
    assert_eq!(
        observe_native_manual_card_selection(after.scope, card, saved, after, C::Free(2)),
        Ok(D::SameTileReplayNoNewReward)
    );
    assert_eq!(
        observe_native_manual_card_selection(after.scope, card, saved, after, C::Free(1)),
        Ok(D::RejectedUnavailable22)
    );
    assert_eq!(
        observe_native_manual_card_selection(after.scope, card, saved, after, C::Paid(1)),
        Ok(D::RejectedUnavailable22)
    );
    // A durable result cannot be attributed to another requested tile.
    let wrong = saved_round(round, 1);
    assert_eq!(
        observe_native_manual_free_outcome(intent, wrong.scope, saved, wrong),
        Err(E::InconsistentRound)
    );
}
#[test]
fn inactive_shape_unknown_and_stale_round_are_distinct() {
    let (card, pending, round) = fixture();
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, round, C::Invalid),
        Ok(D::RejectedInactiveOrShape20)
    );
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, round, C::Free(4)),
        Ok(D::RejectedInactiveOrShape20)
    );
    let inactive = NativeManualCardRound {
        card_layout_ready: Some(false),
        ..round
    };
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, inactive, C::Free(2)),
        Ok(D::RejectedInactiveOrShape20)
    );
    let unknown = NativeManualCardRound {
        settlement_published: None,
        ..round
    };
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, unknown, C::Free(2)),
        Err(E::Unknown)
    );
    let unknown = NativeManualCardRound {
        complete_owner_observation: None,
        ..round
    };
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, unknown, C::Free(2)),
        Err(E::Unknown)
    );
    let uncertain = NativeDgn3FreeCardStateObservation {
        completeness: Complete::OutcomeUnknown,
        ..pending
    };
    assert!(
        observe_native_manual_card_selection(round.scope, card, uncertain, round, C::Free(2))
            .is_err()
    );
    let after = saved_round(round, 2);
    assert_eq!(
        observe_native_manual_card_selection(round.scope, card, pending, after, C::Free(2)),
        Err(E::WrongScope)
    );
    assert_eq!(
        observe_native_manual_card_selection(after.scope, card, pending, after, C::Free(2)),
        Err(E::InconsistentRound)
    );
    let other = NativeManualCardRound {
        scope: NativeManualCardScope {
            card: NativeDgn3FreeCardScope {
                entry_utc_ticks: round.scope.card.entry_utc_ticks + 1,
                ..round.scope.card
            },
            ..round.scope
        },
        ..round
    };
    assert_eq!(
        observe_native_manual_card_selection(other.scope, card, pending, other, C::Free(2)),
        Err(E::WrongScope)
    );
}
#[test]
fn source_mail_reservation_and_delivery_are_distinct_existing_observations() {
    let (card, pending, round) = fixture();
    let D::ObserveFirstFreeSelection(intent) =
        observe_native_manual_card_selection(round.scope, card, pending, round, C::Free(0))
            .unwrap()
    else {
        panic!("candidate");
    };
    let after = saved_round(round, 0);
    let reward = card.source().reward;
    let reserved = NativeDgn3FreeCardStateObservation {
        pending: None,
        reward_receipt: Some(true),
        pending_mail_item: Some(reward.item),
        gold: reward.gold,
        ..pending
    };
    assert_eq!(
        observe_native_manual_free_outcome(intent, after.scope, reserved, after),
        Ok(O::ObservedMailPending)
    );
    let delivered = NativeDgn3FreeCardStateObservation {
        pending_mail_item: None,
        mail_observation: Mail::MatchingMailObserved {
            scope: pending.scope,
            item: reward.item,
            count: 1,
        },
        ..reserved
    };
    assert_eq!(
        observe_native_manual_free_outcome(intent, after.scope, delivered, after),
        Ok(O::ObservedMailDelivered)
    );
    assert_eq!(
        observe_native_manual_card_selection(after.scope, card, reserved, after, C::Free(0)),
        Ok(D::SameTileReplayNoNewReward)
    );
    let wrong = NativeDgn3FreeCardStateObservation {
        gold: reward.gold * 2,
        ..delivered
    };
    assert!(observe_native_manual_free_outcome(intent, after.scope, wrong, after).is_err());
}
