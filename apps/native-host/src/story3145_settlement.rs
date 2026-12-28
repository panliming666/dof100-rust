//! Narrow, naturally entered 3145 story settlement and its original exit card.
//! Admission is the current authoritative story route and persisted ready
//! objective. Never reinterpret a story as an ordinary base-room run.
use crate::{
    ordinary3_cards::{CardAssetCandidate, CardClaimContext, CardClaimPlan},
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_pickup::{commit_candidate, credit_gold, item_update, receive_gear, wallet},
    ordinary3_settlement::{
        CardDraw, OrdinaryCardRound, OrdinaryCardState, OrdinarySettlementContext,
        OrdinarySettlementPlan, card_owners, clear_experience, clear_reward, draw_round,
        play_result,
    },
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}

fn persisted<'a>(
    snapshot: &'a NativeAccountSnapshot,
    selected: &CharacterRecord,
) -> Result<&'a CharacterRecord, StoreError> {
    if selected.account_id != snapshot.account.id || selected.job != 9 {
        return Err(invalid());
    }
    let row = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
        .ok_or_else(invalid)?;
    if *row != crate::selection_switch::source_selected_physical(snapshot, selected)? {
        return Err(StoreError::RevisionConflict);
    }
    Ok(row)
}

fn card_key(ticks: i64) -> Result<String, StoreError> {
    if ticks <= 0 {
        return Err(invalid());
    }
    Ok(format!("card:{ticks}"))
}

fn no_entry(state: &Value, field: &str, key: &str) -> bool {
    match state.get(field) {
        None => true,
        Some(value) => value.as_object().is_some_and(|map| !map.contains_key(key)),
    }
}

fn exact_pending(state: &Value, key: &str, item: u32, gold: u32) -> bool {
    state
        .get("pending_story_cards")
        .and_then(Value::as_object)
        .is_some_and(|pending| {
            pending.len() == 1
                && pending
                    .get(key)
                    .and_then(Value::as_object)
                    .is_some_and(|entry| {
                        entry.len() == 2
                            && entry.get("item").and_then(Value::as_u64) == Some(u64::from(item))
                            && entry.get("gold").and_then(Value::as_u64) == Some(u64::from(gold))
                    })
        })
}

fn allowed_card(item: u32) -> Result<bool, StoreError> {
    // Validated ordinary original card-claim catalog, not client-supplied ids.
    crate::ordinary3_cards::validate_catalog()?;
    Ok(crate::ordinary3_cards::metadata()?["Items"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .any(|row| row["Item"].as_u64() == Some(u64::from(item))))
}

fn round_draw(
    cards: &OrdinaryCardState,
    selected: &CharacterRecord,
) -> Result<CardDraw, StoreError> {
    let round = cards.round.as_ref().ok_or_else(invalid)?;
    let item = cards.card_equipment;
    if round.members != [selected.id]
        || round.rewards.len() != 1
        || round.rewards.get(&0).copied() != Some(item)
        || round.paid_rewards.len() != 1
        || round.gold.len() != 1
        || !round.daybreak_counts.is_empty()
        || !round.hope_counts.is_empty()
        || !round.field_card_mail.is_empty()
        || !round.published_raid_loot.is_empty()
        || !round.free_owners.is_empty()
        || !round.paid_owners.is_empty()
        || cards.free_card_index >= 0
        || cards.free_card_claimed
        || cards.paid_card_index >= 0
        || cards.paid_card_revealed
    {
        return Err(invalid());
    }
    let paid = *round.paid_rewards.get(&0).ok_or_else(invalid)?;
    let gold = *round.gold.get(&0).ok_or_else(invalid)?;
    if !(170..=23000).contains(&gold) || !allowed_card(item)? || !allowed_card(paid)? {
        return Err(invalid());
    }
    Ok(CardDraw {
        free: item,
        paid,
        gold,
    })
}

pub(crate) fn plan46(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let mut out = OrdinarySettlementPlan {
        globals: snapshot.globals.clone(),
        character: selected.clone(),
        runtime: context.runtime.clone(),
        cards: context.cards.clone(),
        packets: vec![],
        candidate: None,
        candidate_globals: None,
        requires_save: false,
        save_failed: false,
        last_mastery_experience: None,
    };
    if !context.current_owner
        || !context.runtime.settlement_started
        || context.runtime.settlement_published
    {
        return Ok(out);
    }
    let row = persisted(snapshot, selected)?;
    if !crate::story3145_combat::settlement_ready(
        snapshot,
        row,
        context.runtime,
        context.current_owner,
    )? || body.len() != 16
        || context.runtime.player_dead
        || context.runtime.entry_pet_serial != 0
        || row.level >= 100
        || context.activities_master_enabled
        || context.guild_present
        || context.opal_active
        || !context.boosts.reward_grade
        || context.boosts.black_diamond
        || context.boosts.fruit
        || context.boosts.assault
        || context.boosts.joann
        || context.runtime.dungeon_difficulty != 0
        || out.cards.card_layout_ready
        || out.cards.card_scroll_ready
    {
        return Err(invalid());
    }
    let ticks = context.runtime.dungeon_entered_at_ticks;
    let key = card_key(ticks)?;
    let state = row.state()?;
    if state.get("story_clear_entry").is_some()
        || state.get("pending_story_cards").is_some()
        || !no_entry(&state, "dungeon_reward_receipts", &key)
        || !no_entry(&state, "pending_story_card_mail", &key)
    {
        return Err(invalid());
    }
    // The already proven ordinary dungeon-three source clear formula includes
    // the actual legacy QQ reward grade. Other modifiers remain closed.
    let award = clear_experience(
        row.level,
        context.runtime.dungeon_difficulty,
        context.adventure_level,
        context.boosts,
    )?;
    if award.experience == 0 {
        return Err(invalid());
    }
    if out.cards.round.is_none() {
        if out.cards.card_equipment != 0 {
            return Err(invalid());
        }
        let draw = draw_round(row.level, 0, random)?;
        out.cards.card_equipment = draw.free;
        out.cards.round = Some(OrdinaryCardRound::solo(row.id, draw));
    }
    let draw = round_draw(&out.cards, row)?;
    let total = row
        .effective_experience()?
        .checked_add(u64::from(award.experience))
        .ok_or_else(invalid)?;
    let level = dof100_domain::native_level_progression::level_for_experience(total);
    let mut candidate = crate::premium_reconcile::grant_growth_experience(row, total, level)?;
    let mut next = candidate.state()?;
    // Source CommitStoryClear reserves exactly the original frozen draw and
    // records this visit atomically with experience, before any result notice.
    next["pending_story_cards"] = json!({(key): {"item": draw.free, "gold": draw.gold}});
    next["story_clear_entry"] = json!(ticks);
    candidate.state_json = next.to_string();
    out.candidate = Some(candidate.clone());
    out.candidate_globals = Some(snapshot.globals.clone());
    out.requires_save = true;
    out.runtime.cards = out.cards.clone();
    if !context.store_ok {
        out.save_failed = true;
        return Ok(out);
    }
    out.character = crate::selection_switch::source_selected_runtime(snapshot, &candidate)?;
    out.runtime.settlement_published = true;
    let elapsed = context
        .now_ticks
        .saturating_sub(ticks)
        .div_euclid(10_000)
        .clamp(0, i64::from(i32::MAX)) as u32;
    out.packets
        .push(packet(0, 34, play_result(row.id, elapsed, body[10])));
    out.packets.push(crate::tutorial_combat::experience_packet(
        &out.character,
        &out.globals,
    )?);
    out.packets
        .push(packet(0, 35, clear_reward(award.experience, draw)?));
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let source = crate::inventory::runtime_row(snapshot, &out.character, context.now)?;
    out.packets.push(packet(
        0,
        561,
        crate::quest_progress::NativeQuestProgressView::new(
            &source,
            quests,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            context.now,
        )?
        .active561()?,
    ));
    if out.character.level > row.level {
        let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
        out.packets.push(packet(
            0,
            19,
            crate::skills::skill19_body(
                &out.character,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(context.now),
            )?,
        ));
        let events = BTreeSet::new();
        let environment = crate::quests::QuestEnvironment {
            visible_events: &events,
            sanctuary_week: -1,
        };
        out.packets.push(packet(
            0,
            21,
            quests
                .entry_view(&source, &environment)?
                .available_quest21()
                .to_vec(),
        ));
    }
    let mut fatigue = context
        .fatigue_limit
        .saturating_sub(context.remaining_fatigue)
        .to_le_bytes()
        .to_vec();
    fatigue.extend(context.fatigue_limit.to_le_bytes());
    fatigue.extend([0; 6]);
    out.packets.push(packet(0, 36, fatigue));
    Ok(out)
}

/// Only the current original completed visit's already-persisted free card.
/// No manual choice, paid card, other visit, missing reservation fallback,
/// recovery or mailbox grant is available on this narrow path.
pub(crate) fn plan_exit_free(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    let row = persisted(snapshot, selected)?;
    let mut out = CardClaimPlan {
        globals: snapshot.globals.clone(),
        character: selected.clone(),
        stored_character: row.clone(),
        runtime: context.runtime.clone(),
        cards: context.cards.clone(),
        packets: vec![],
        asset_candidate: None,
        reserve_candidate: None,
        mail_candidate: None,
        confirm_candidate: None,
        persisted_document: context.persisted_mailbox.cloned(),
        runtime_document: context.mailbox.cloned(),
    };
    if !context.current_owner
        || !context.runtime.settlement_published
        || out.cards.free_card_claimed
    {
        return Ok(out);
    }
    if !crate::story3145_combat::exit_ready(snapshot, row, context.runtime, context.current_owner)?
    {
        return Err(invalid());
    }
    let ticks = context.runtime.dungeon_entered_at_ticks;
    let key = card_key(ticks)?;
    let state = row.state()?;
    let draw = round_draw(&out.cards, row)?;
    if state.get("story_clear_entry").and_then(Value::as_i64) != Some(ticks)
        || !no_entry(&state, "dungeon_reward_receipts", &key)
        || !no_entry(&state, "pending_story_card_mail", &key)
        || !exact_pending(&state, &key, draw.free, draw.gold)
    {
        return Err(invalid());
    }
    let before_projection = crate::inventory::runtime_row(snapshot, row, context.now)?;
    let before = crate::tutorial_flags::inventory(&before_projection.state()?, context.now);
    let gold = i32::try_from(draw.gold).map_err(|_| invalid())?;
    let balance = wallet(&state, "gold")
        .checked_add(gold)
        .ok_or_else(invalid)?;
    let Some(mut next) = receive_gear(snapshot, row, i64::from(draw.free), context.now)? else {
        // Original full-bag mail path is deliberately not supported here.
        return Err(invalid());
    };
    if !exact_pending(&next, &key, draw.free, draw.gold) {
        return Err(invalid());
    }
    next.as_object_mut()
        .ok_or_else(invalid)?
        .remove("pending_story_cards");
    if next.get("dungeon_reward_receipts").is_none() {
        next["dungeon_reward_receipts"] = json!({});
    }
    let receipts = next
        .get_mut("dungeon_reward_receipts")
        .and_then(Value::as_object_mut)
        .ok_or_else(invalid)?;
    if receipts.insert(key, json!(true)).is_some() {
        return Err(invalid());
    }
    next["gold"] = json!(balance);
    let candidate = commit_candidate(snapshot, row, next, context.now)?;
    let globals = credit_gold(snapshot, row, gold, context.now)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    let runtime_row = crate::selection_switch::source_selected_runtime(&projected, &candidate)?;
    let after_projection = crate::inventory::runtime_row(&projected, &candidate, context.now)?;
    let after = crate::tutorial_flags::inventory(&after_projection.state()?, context.now);
    let added = after
        .iter()
        .filter(|entry| !before.contains(entry))
        .collect::<Vec<_>>();
    if !before.iter().all(|entry| after.contains(entry)) || added.len() != 1 {
        return Err(invalid());
    }
    let (slot, item, count) = *added[0];
    if item != i64::from(draw.free) || count != 1 {
        return Err(invalid());
    }
    // The random tile is merely the source reveal selection. It cannot
    // influence the item/gold, which came from the matching durable reserve.
    let card = i32::try_from(random.draw(DrawKind::NextMax, 0, 4)?).map_err(|_| invalid())?;
    if !(0..4).contains(&card) {
        return Err(invalid());
    }
    out.asset_candidate = Some(CardAssetCandidate {
        character: candidate.clone(),
        globals: globals.clone(),
    });
    if !context.asset_store_ok {
        return Ok(out);
    }
    out.character = runtime_row;
    out.stored_character = candidate;
    out.globals = globals;
    out.cards.card_layout_ready = true;
    out.cards.free_card_index = card;
    out.cards.free_card_claimed = true;
    out.cards.auto_card_due_ticks = 0;
    let round = out.cards.round.as_mut().ok_or_else(invalid)?;
    round.free_owners.insert(card, 0);
    out.packets.push(packet(
        0,
        14,
        item_update(
            &out.character.state()?,
            slot,
            item,
            count,
            crate::repair_catalog::max_durability(draw.free)?,
        )?,
    ));
    let mut wallet_packet = vec![0; 156];
    wallet_packet[1] = 1;
    wallet_packet[9..13].copy_from_slice(&(balance as u32).to_le_bytes());
    out.packets.push(packet(0, 14, wallet_packet));
    out.packets
        .push(packet(1, 71, card_owners(round, Some(row.id))));
    round.published_free.entry(row.id).or_default().insert(card);
    out.runtime.cards = out.cards.clone();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_current_pending_card_only() {
        let key = "card:123";
        let exact = json!({"pending_story_cards": {(key): {"item": 7, "gold": 170}}});
        assert!(exact_pending(&exact, key, 7, 170));
        assert!(!exact_pending(&exact, key, 8, 170));
        assert!(!exact_pending(&exact, key, 7, 171));
        assert!(!exact_pending(&exact, "card:124", 7, 170));
        assert!(!exact_pending(&json!({}), key, 7, 170));
        assert!(!exact_pending(
            &json!({"pending_story_cards": {(key): {"item": 7, "gold": 170, "count": 2}}}),
            key,
            7,
            170
        ));
        assert!(!no_entry(
            &json!({"dungeon_reward_receipts": {(key): true}}),
            "dungeon_reward_receipts",
            key
        ));
        assert!(!no_entry(
            &json!({"pending_story_card_mail": []}),
            "pending_story_card_mail",
            key
        ));
    }
}
