//! Opaque observation of the actual committed ordinary 3149 C46. The
//! original combat terminal, physical transaction and frozen draw are
//! independent requirements. No card, item or new receipt is created here.
use crate::{
    ordinary3_settlement::{CardDraw, OrdinaryCardState},
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    story3149_combat::VerifiedStory3149PostTerminal,
};
use std::collections::BTreeMap;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3149Settled {
    terminal: VerifiedStory3149PostTerminal,
    revision: i64,
    previous: i64,
    current: i64,
    draw: CardDraw,
}

fn frozen_round_matches(
    cards: &OrdinaryCardState,
    row: &CharacterRecord,
    draw: &CardDraw,
    claimed: bool,
) -> bool {
    let Some(round) = cards.round.as_ref() else {
        return false;
    };
    cards.card_equipment == draw.free
        && round.members == [row.id]
        && round.rewards == BTreeMap::from([(0, draw.free)])
        && round.paid_rewards == BTreeMap::from([(0, draw.paid)])
        && round.gold == BTreeMap::from([(0, draw.gold)])
        && round.paid_owners.is_empty()
        && cards.paid_card_index == -1
        && !cards.paid_card_revealed
        && round.daybreak_counts.is_empty()
        && round.hope_counts.is_empty()
        && round.field_card_mail.is_empty()
        && round.published_raid_loot.is_empty()
        && if claimed {
            cards.free_card_claimed
                && cards.card_layout_ready
                && (0..4).contains(&cards.free_card_index)
                && cards.auto_card_due_ticks == 0
                && round.free_owners == BTreeMap::from([(cards.free_card_index, 0)])
        } else {
            !cards.free_card_claimed && cards.free_card_index < 0 && round.free_owners.is_empty()
        }
}

/// Sign only after the existing independent physical C46 transaction
/// succeeds, for the exact candidate and original already-frozen draw.
/// The retained actual post-terminal witness cannot be reconstructed from
/// the raw readiness field or the card reservation.
#[allow(clippy::too_many_arguments)]
pub(super) fn verify_saved(
    before_snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    saved_snapshot: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    cards: &OrdinaryCardState,
    draw: CardDraw,
) -> Result<Option<VerifiedStory3149Settled>, StoreError> {
    let (Some(terminal), Some(entry)) = (
        runtime.story3149_terminal.as_ref(),
        runtime.story3149_entry.as_ref(),
    ) else {
        return Ok(None);
    };
    let state = before.state()?;
    let Some(previous) = state["story_clear_entry"].as_i64() else {
        return Ok(None);
    };
    let current = runtime.dungeon_entered_at_ticks;
    let revision = before_snapshot
        .revision
        .checked_add(1)
        .ok_or_else(invalid)?;
    let mut expected = before_snapshot.characters.clone();
    let Some(index) = expected.iter().position(|row| row == before) else {
        return Ok(None);
    };
    expected[index] = candidate.clone();
    let old_account = &before_snapshot.account;
    let saved_account = &saved_snapshot.account;
    if runtime.story3149_settled.is_some()
        || !terminal.matches_current(before_snapshot, before, runtime, current_owner)?
        || &runtime.cards != cards
        || !frozen_round_matches(cards, before, &draw, false)
        || saved_snapshot.revision != revision
        || saved_snapshot.characters != expected
        || saved_snapshot.globals != before_snapshot.globals
        || saved_account.id != old_account.id
        || saved_account.created != old_account.created
        || saved_account.password_hash != old_account.password_hash
        || saved_account.other != old_account.other
        || candidate.id != before.id
        || candidate.account_id != before.account_id
        || !terminal.same_current_terminal(saved_snapshot, candidate, runtime, current_owner)?
        || !entry.matches_pending_scope(saved_snapshot, candidate, runtime, current_owner, &draw)?
        || !crate::story3149_archive::after_clear_save(
            &state,
            &candidate.state()?,
            previous,
            current,
            Some(&draw),
        )
    {
        return Ok(None);
    }
    Ok(Some(VerifiedStory3149Settled {
        terminal: terminal.clone(),
        revision,
        previous,
        current,
        draw,
    }))
}

impl VerifiedStory3149Settled {
    pub(crate) fn draw(&self) -> &CardDraw {
        &self.draw
    }

    fn same_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(runtime.story3149_settled.as_ref() == Some(self)
            && runtime.story3149_terminal.as_ref() == Some(&self.terminal)
            && runtime.settlement_started
            && runtime.settlement_published
            && runtime.dungeon_entered_at_ticks == self.current
            && snapshot.revision >= self.revision
            && self
                .terminal
                .same_current_terminal(snapshot, row, runtime, current_owner)?)
    }

    /// Actual still-pending current free card; no other claim or current
    /// pickup can be inferred from an archive marker.
    pub(crate) fn archive_entries(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<(i64, i64)>, StoreError> {
        let Some(entry) = runtime.story3149_entry.as_ref() else {
            return Ok(None);
        };
        Ok((self.same_current(snapshot, row, runtime, current_owner)?
            && frozen_round_matches(&runtime.cards, row, &self.draw, false)
            && entry.matches_pending_scope(snapshot, row, runtime, current_owner, &self.draw)?)
        .then_some((self.previous, self.current)))
    }

    /// Only the exact normal current free-card ownership and successful
    /// physical claim can proceed to the original town return.
    pub(crate) fn claimed_entries(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<Option<(i64, i64)>, StoreError> {
        let Some(entry) = runtime.story3149_entry.as_ref() else {
            return Ok(None);
        };
        Ok((self.same_current(snapshot, row, runtime, current_owner)?
            && snapshot.revision > self.revision
            && frozen_round_matches(&runtime.cards, row, &self.draw, true)
            && entry.matches_claimed_scope(snapshot, row, runtime, current_owner)?)
        .then_some((self.previous, self.current)))
    }
}
