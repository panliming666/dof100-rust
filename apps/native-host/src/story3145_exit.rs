//! Narrow original 3145 return after the real current-entry card has been
//! claimed. No card creation, claim, delivery recovery or new owner transition.
use crate::{
    ordinary3_exit::{self, Ordinary3ExitContext},
    ordinary3_exit_session::{self, OrdinaryExitStep},
    room_loading::RoomRuntime,
    store::{AccountRecord, CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError},
    town_rest::TownRestCache,
};
use serde_json::Value;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn same_account(left: &AccountRecord, right: &AccountRecord) -> bool {
    left.id == right.id
        && left.created == right.created
        && left.password_hash == right.password_hash
        && left.other == right.other
}

fn empty_pending(state: &Value, field: &str) -> bool {
    state
        .get(field)
        .is_none_or(|value| value.is_null() || value.as_object().is_some_and(|v| v.is_empty()))
}

fn receipt_is_current(state: &Value, ticks: i64) -> bool {
    if ticks <= 0 || state.get("story_clear_entry").and_then(Value::as_i64) != Some(ticks) {
        return false;
    }
    let key = format!("card:{ticks}");
    state
        .get("dungeon_reward_receipts")
        .and_then(Value::as_object)
        .and_then(|receipts| receipts.get(&key))
        .and_then(Value::as_bool)
        == Some(true)
        && empty_pending(state, "pending_story_cards")
        && empty_pending(state, "pending_story_card_mail")
}

fn current_solo_claim(row: &CharacterRecord, runtime: &RoomRuntime) -> bool {
    let cards = &runtime.cards;
    let Some(round) = cards.round.as_ref() else {
        return false;
    };
    cards.free_card_claimed
        && cards.card_layout_ready
        && (0..4).contains(&cards.free_card_index)
        && cards.paid_card_index == -1
        && !cards.paid_card_revealed
        && cards.auto_card_due_ticks == 0
        && cards.card_equipment != 0
        && round.members.as_slice() == [row.id]
        && round.rewards.len() == 1
        && round.rewards.get(&0) == Some(&cards.card_equipment)
        && round.gold.len() == 1
        && round
            .gold
            .get(&0)
            .is_some_and(|gold| (170..=23000).contains(gold))
        && round.free_owners.len() == 1
        && round.free_owners.get(&cards.free_card_index) == Some(&0)
        && round.paid_owners.is_empty()
        && round.field_card_mail.is_empty()
        && round.daybreak_counts.is_empty()
        && round.hope_counts.is_empty()
}

/// Return only the actual source-proven first story entry. The caller has
/// already completed the real current-entry card claim, and retains the
/// normal connection's current-owner command guard across this operation.
/// This location is the original gate, not a new public-street resume entry.
pub(crate) fn prepare_exit_after_card(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &Ordinary3ExitContext<'_, '_>,
    cache: Option<&TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<OrdinaryExitStep, StoreError> {
    let runtime = context.runtime;
    if !context.selected
        || !context.current_owner
        || context.pending_clear
        || context.unclaimed_free_card
        || !body.is_empty()
        || row.job != 9
        || !(2..70).contains(&row.level)
        || runtime.phase != "Dungeon"
        || runtime.in_login_room
        || runtime.player_dead
        || !runtime.settlement_started
        || !runtime.settlement_published
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
        || runtime.pre_dungeon_x <= 0
        || runtime.pre_dungeon_y <= 0
        || runtime.pre_dungeon_dir > 7
        || !current_solo_claim(row, runtime)
        || !receipt_is_current(&row.state()?, runtime.dungeon_entered_at_ticks)
    {
        return Err(invalid());
    }

    // The ordinary exit may be a zero-write operation. Re-read the actual
    // physical account projection rather than trusting a stale cached role.
    let live = store.account_snapshot(&row.account_id)?;
    if live.account.id != row.account_id
        || live.revision != snapshot.revision
        || !same_account(&live.account, &snapshot.account)
        || live.characters != snapshot.characters
        || live.globals != snapshot.globals
        || live
            .characters
            .iter()
            .filter(|current| current.id == row.id)
            .count()
            != 1
        || !live.characters.iter().any(|current| current == row)
    {
        return Err(StoreError::RevisionConflict);
    }
    if !crate::story3145_combat::exit_ready(&live, row, runtime, context.current_owner)? {
        return Err(invalid());
    }

    // A cleared early route does not perform retreat or high-level title
    // accounting. Check the pure existing return planner first; the narrow
    // story exit must not introduce another physical write or asset change.
    let planned = ordinary3_exit::plan_after_card_attempt(
        &live,
        row,
        body,
        &Ordinary3ExitContext {
            rest_store_ok: true,
            title_store_ok: true,
            ..*context
        },
    )?;
    if planned.rest_candidate.is_some()
        || planned.title_candidate.is_some()
        || planned.town_rest_reset.is_some()
        || planned.character != *row
        || planned.runtime.phase != "Town"
        || planned.runtime.town != runtime.pre_dungeon_town
        || planned.runtime.area != runtime.pre_dungeon_area
        || planned.runtime.x != runtime.pre_dungeon_x
        || planned.runtime.y != runtime.pre_dungeon_y
        || planned.runtime.dir != runtime.pre_dungeon_dir
        || planned.runtime.player_dead
        || planned.runtime.accepted_quests != runtime.accepted_quests
    {
        return Err(invalid());
    }

    let step = ordinary3_exit_session::prepare_exit_after_card_attempt(
        store, &live, row, body, context, cache, monotonic,
    )?;
    if step.character != *row
        || step.runtime != planned.runtime
        || step.snapshot.revision != live.revision
        || !same_account(&step.snapshot.account, &live.account)
        || step.snapshot.characters != live.characters
        || step.snapshot.globals != live.globals
        || step.rest_failed.is_some()
        || step.title_failed.is_some()
        || step.reset_tick.is_some()
    {
        return Err(invalid());
    }
    Ok(step)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn current_receipt_requires_same_entry_and_no_pending_state() {
        let state = json!({
            "story_clear_entry": 101,
            "dungeon_reward_receipts": {"card:101": true}
        });
        assert!(receipt_is_current(&state, 101));
        assert!(!receipt_is_current(&state, 102));
        assert!(!receipt_is_current(&state, 0));
        for invalid in [
            json!({"story_clear_entry":101}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":false}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:102":true}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":true},
                   "pending_story_cards":{"card:101":{}}}),
            json!({"story_clear_entry":101,"dungeon_reward_receipts":{"card:101":true},
                   "pending_story_card_mail":[]}),
        ] {
            assert!(!receipt_is_current(&invalid, 101));
        }
    }
}
