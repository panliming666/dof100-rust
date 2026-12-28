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
    plan46_inner(
        snapshot,
        selected,
        body,
        context,
        random,
        (None, None, None, None),
    )
}

/// The existing story settlement formula, only for a live acknowledged
/// 3146 terminal whose preceding consumed receipt is still intact.
pub(crate) fn plan46_story3146(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let row = persisted(snapshot, selected)?;
    let (prior, current) = context
        .runtime
        .story3146_terminal
        .as_ref()
        .ok_or_else(invalid)?
        .archive_entries(snapshot, row, context.runtime, context.current_owner)?
        .ok_or_else(invalid)?;
    let confirmed = crate::story3146_pickup::confirmed_keys(
        snapshot,
        row,
        context.runtime,
        context.current_owner,
    )?
    .ok_or_else(invalid)?;
    if !crate::story3146_archive::before_clear_save(&row.state()?, prior, current, &confirmed) {
        return Err(invalid());
    }
    plan46_inner(
        snapshot,
        selected,
        body,
        context,
        random,
        (Some((prior, current)), None, None, None),
    )
}

/// Same original story settlement stages, using the actual dungeon 6
/// clear basis only after its own physically saved ready terminal proof.
pub(crate) fn plan46_story3147(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let row = persisted(snapshot, selected)?;
    let terminal = context
        .runtime
        .story3147_terminal
        .as_ref()
        .ok_or_else(invalid)?;
    if !terminal.matches_current(snapshot, row, context.runtime, context.current_owner)? {
        return Err(invalid());
    }
    let state = row.state()?;
    let previous = state["story_clear_entry"].as_i64().ok_or_else(invalid)?;
    let current = context.runtime.dungeon_entered_at_ticks;
    if !crate::story3147_archive::before_clear_save(&state, previous, current) {
        return Err(invalid());
    }
    plan46_inner(
        snapshot,
        selected,
        body,
        context,
        random,
        (None, Some((previous, current)), None, None),
    )
}

/// Actual fourth source ordinary story settlement, using its own dungeon 9 table.
pub(crate) fn plan46_story3148(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let row = persisted(snapshot, selected)?;
    let terminal = context
        .runtime
        .story3148_terminal
        .as_ref()
        .ok_or_else(invalid)?;
    if !terminal.matches_current(snapshot, row, context.runtime, context.current_owner)? {
        return Err(invalid());
    }
    let state = row.state()?;
    let previous = state["story_clear_entry"].as_i64().ok_or_else(invalid)?;
    let current = context.runtime.dungeon_entered_at_ticks;
    if !crate::story3148_archive::before_clear_save(&state, previous, current) {
        return Err(invalid());
    }
    plan46_inner(
        snapshot,
        selected,
        body,
        context,
        random,
        (None, None, Some((previous, current)), None),
    )
}

/// Actual fifth ordinary source settlement, using its own dungeon 7 table.
pub(crate) fn plan46_story3149(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let row = persisted(snapshot, selected)?;
    let terminal = context
        .runtime
        .story3149_terminal
        .as_ref()
        .ok_or_else(invalid)?;
    if !terminal.matches_current(snapshot, row, context.runtime, context.current_owner)? {
        return Err(invalid());
    }
    let state = row.state()?;
    let previous = state["story_clear_entry"].as_i64().ok_or_else(invalid)?;
    let current = context.runtime.dungeon_entered_at_ticks;
    if !crate::story3149_archive::before_clear_save(&state, previous, current) {
        return Err(invalid());
    }
    plan46_inner(
        snapshot,
        selected,
        body,
        context,
        random,
        (None, None, None, Some((previous, current))),
    )
}

type StoryEntry = Option<(i64, i64)>;

fn plan46_inner(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
    stories: (StoryEntry, StoryEntry, StoryEntry, StoryEntry),
) -> Result<OrdinarySettlementPlan, StoreError> {
    let (story3146, story3147, story3148, story3149) = stories;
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
    if u8::from(story3146.is_some())
        + u8::from(story3147.is_some())
        + u8::from(story3148.is_some())
        + u8::from(story3149.is_some())
        > 1
        || (story3146.is_none()
            && story3147.is_none()
            && story3148.is_none()
            && story3149.is_none()
            && !crate::story3145_combat::settlement_ready(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?)
        || body.len() != 16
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
    if let Some((previous, current)) = story3149 {
        if current != ticks
            || context.runtime.dungeon_id != 7
            || !crate::story3149_entry::terminal_scope(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            || !crate::story3149_archive::before_clear_save(&state, previous, current)
        {
            return Err(invalid());
        }
    } else if let Some((previous, current)) = story3148 {
        if current != ticks
            || context.runtime.dungeon_id != 9
            || !crate::story3148_entry::terminal_scope(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            || !crate::story3148_archive::before_clear_save(&state, previous, current)
        {
            return Err(invalid());
        }
    } else if let Some((previous, current)) = story3147 {
        if current != ticks
            || context.runtime.dungeon_id != 6
            || !crate::story3147_entry::terminal_scope(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            || !crate::story3147_archive::before_clear_save(&state, previous, current)
        {
            return Err(invalid());
        }
    } else if let Some((prior, current)) = story3146 {
        let confirmed = crate::story3146_pickup::confirmed_keys(
            snapshot,
            row,
            context.runtime,
            context.current_owner,
        )?
        .ok_or_else(invalid)?;
        if current != ticks
            || !crate::story3146_archive::before_clear_save(&state, prior, current, &confirmed)
        {
            return Err(invalid());
        }
    } else if state.get("story_clear_entry").is_some()
        || state.get("pending_story_cards").is_some()
        || !no_entry(&state, "dungeon_reward_receipts", &key)
        || !no_entry(&state, "pending_story_card_mail", &key)
    {
        return Err(invalid());
    }
    // The already proven ordinary dungeon-three source clear formula includes
    // the actual legacy QQ reward grade. Other modifiers remain closed.

    let award = if story3149.is_some() {
        crate::ordinary3_settlement::clear_experience_for_dungeon(
            7,
            row.level,
            context.runtime.dungeon_difficulty,
            context.adventure_level,
            context.boosts,
        )
    } else if story3148.is_some() {
        crate::ordinary3_settlement::clear_experience_for_dungeon(
            9,
            row.level,
            context.runtime.dungeon_difficulty,
            context.adventure_level,
            context.boosts,
        )
    } else if story3147.is_some() {
        crate::ordinary3_settlement::clear_experience_for_dungeon(
            6,
            row.level,
            context.runtime.dungeon_difficulty,
            context.adventure_level,
            context.boosts,
        )
    } else {
        clear_experience(
            row.level,
            context.runtime.dungeon_difficulty,
            context.adventure_level,
            context.boosts,
        )
    }?;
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
    if let Some((previous, current)) = story3149 {
        if !crate::story3149_archive::after_clear_save(
            &state,
            &next,
            previous,
            current,
            Some(&draw),
        ) {
            return Err(invalid());
        }
    } else if let Some((previous, current)) = story3148 {
        if !crate::story3148_archive::after_clear_save(
            &state,
            &next,
            previous,
            current,
            Some(&draw),
        ) {
            return Err(invalid());
        }
    } else if let Some((previous, current)) = story3147 {
        if !crate::story3147_archive::after_clear_save(
            &state,
            &next,
            previous,
            current,
            Some(&draw),
        ) {
            return Err(invalid());
        }
    }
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

/// Confirm the successful independent physical clear save against the same
/// live pre-save witness and original frozen server draw. No grant here.
pub(crate) fn verify_story3146_saved(
    before_snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &crate::room_loading::RoomRuntime,
    current_owner: bool,
    saved_snapshot: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    cards: &OrdinaryCardState,
) -> Result<Option<crate::story3146_combat::VerifiedStory3146Settled>, StoreError> {
    let witness = runtime.story3146_terminal.as_ref().ok_or_else(invalid)?;
    if witness
        .archive_entries(before_snapshot, before, runtime, current_owner)?
        .is_none()
    {
        return Ok(None);
    }
    let draw = round_draw(cards, before)?;
    witness.after_clear_save(
        before_snapshot,
        before,
        runtime,
        current_owner,
        saved_snapshot,
        candidate,
        draw,
    )
}

/// Confirm only the actual saved third visit and its original frozen draw.
pub(crate) fn verify_story3147_saved(
    before_snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &crate::room_loading::RoomRuntime,
    current_owner: bool,
    saved_snapshot: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    cards: &OrdinaryCardState,
) -> Result<Option<crate::story3147_settlement::VerifiedStory3147Settled>, StoreError> {
    let draw = round_draw(cards, before)?;
    crate::story3147_settlement::verify_saved(
        before_snapshot,
        before,
        runtime,
        current_owner,
        saved_snapshot,
        candidate,
        cards,
        draw,
    )
}

/// Only the current original completed visit's already-persisted free card.
/// No manual choice, paid card, other visit, missing reservation fallback,
/// recovery or mailbox grant is available on this narrow path.
pub(crate) fn verify_story3148_saved(
    before_snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &crate::room_loading::RoomRuntime,
    current_owner: bool,
    saved_snapshot: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    cards: &OrdinaryCardState,
) -> Result<Option<crate::story3148_settlement::VerifiedStory3148Settled>, StoreError> {
    let draw = round_draw(cards, before)?;
    crate::story3148_settlement::verify_saved(
        before_snapshot,
        before,
        runtime,
        current_owner,
        saved_snapshot,
        candidate,
        cards,
        draw,
    )
}

/// Only the current original completed visit's already-persisted free card.
/// No manual choice, paid card, other visit, missing reservation fallback,
/// recovery or mailbox grant is available on this narrow path.
pub(crate) fn verify_story3149_saved(
    before_snapshot: &NativeAccountSnapshot,
    before: &CharacterRecord,
    runtime: &crate::room_loading::RoomRuntime,
    current_owner: bool,
    saved_snapshot: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    cards: &OrdinaryCardState,
) -> Result<Option<crate::story3149_settlement::VerifiedStory3149Settled>, StoreError> {
    let draw = round_draw(cards, before)?;
    crate::story3149_settlement::verify_saved(
        before_snapshot,
        before,
        runtime,
        current_owner,
        saved_snapshot,
        candidate,
        cards,
        draw,
    )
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
    plan_exit_free_core(
        snapshot,
        selected,
        context,
        random,
        (false, false, false, false),
    )
}

pub(crate) fn plan_exit_free_story3146(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    plan_exit_free_core(
        snapshot,
        selected,
        context,
        random,
        (true, false, false, false),
    )
}

pub(crate) fn plan_exit_free_story3147(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    plan_exit_free_core(
        snapshot,
        selected,
        context,
        random,
        (false, true, false, false),
    )
}

pub(crate) fn plan_exit_free_story3148(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    plan_exit_free_core(
        snapshot,
        selected,
        context,
        random,
        (false, false, true, false),
    )
}

pub(crate) fn plan_exit_free_story3149(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    plan_exit_free_core(
        snapshot,
        selected,
        context,
        random,
        (false, false, false, true),
    )
}

fn plan_exit_free_core(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
    route: (bool, bool, bool, bool),
) -> Result<CardClaimPlan, StoreError> {
    let (story3146, story3147, story3148, story3149) = route;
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
    let archive = if story3149 {
        if story3146
            || story3147
            || story3148
            || !crate::story3145_exit::ordinary_story_return_location(row, context.runtime)
        {
            return Err(invalid());
        }
        let witness = context
            .runtime
            .story3149_settled
            .as_ref()
            .ok_or_else(invalid)?;
        let entries = witness
            .archive_entries(snapshot, row, context.runtime, context.current_owner)?
            .ok_or_else(invalid)?;
        if &round_draw(context.cards, row)? != witness.draw() {
            return Err(invalid());
        }
        Some(entries)
    } else if story3148 {
        if story3146
            || story3147
            || !crate::story3145_exit::ordinary_story_return_location(row, context.runtime)
        {
            return Err(invalid());
        }
        let witness = context
            .runtime
            .story3148_settled
            .as_ref()
            .ok_or_else(invalid)?;
        let entries = witness
            .archive_entries(snapshot, row, context.runtime, context.current_owner)?
            .ok_or_else(invalid)?;
        if &round_draw(context.cards, row)? != witness.draw() {
            return Err(invalid());
        }
        Some(entries)
    } else if story3147 {
        if story3146 || !crate::story3145_exit::ordinary_story_return_location(row, context.runtime)
        {
            return Err(invalid());
        }
        let witness = context
            .runtime
            .story3147_settled
            .as_ref()
            .ok_or_else(invalid)?;
        let entries = witness
            .archive_entries(snapshot, row, context.runtime, context.current_owner)?
            .ok_or_else(invalid)?;
        if &round_draw(context.cards, row)? != witness.draw() {
            return Err(invalid());
        }
        Some(entries)
    } else if story3146 {
        if !crate::story3145_exit::ordinary_story_return_location(row, context.runtime) {
            return Err(invalid());
        }
        let witness = context
            .runtime
            .story3146_settled
            .as_ref()
            .ok_or_else(invalid)?;
        let entries = witness
            .archive_entries(snapshot, row, context.runtime, context.current_owner)?
            .ok_or_else(invalid)?;
        if &round_draw(context.cards, row)? != witness.draw() {
            return Err(invalid());
        }
        Some(entries)
    } else {
        if !crate::story3145_combat::exit_ready(
            snapshot,
            row,
            context.runtime,
            context.current_owner,
        )? {
            return Err(invalid());
        }
        None
    };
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
    if let Some((prior, current)) = archive {
        if story3149 {
            if !crate::story3149_archive::after_card_claim(&state, &next, current, Some(&draw)) {
                return Err(invalid());
            }
        } else if story3148 {
            if !crate::story3148_archive::after_card_claim(&state, &next, current, Some(&draw)) {
                return Err(invalid());
            }
        } else if story3147 {
            if !crate::story3147_archive::after_card_claim(&state, &next, current, Some(&draw)) {
                return Err(invalid());
            }
        } else {
            let confirmed = crate::story3146_pickup::confirmed_keys(
                snapshot,
                row,
                context.runtime,
                context.current_owner,
            )?
            .ok_or_else(invalid)?;
            if !crate::story3146_archive::after_card_claim(
                &state,
                &next,
                prior,
                current,
                Some(&draw),
                &confirmed,
            ) {
                return Err(invalid());
            }
        }
    }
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

    #[test]
    fn detached_3146_without_current_witness_cannot_draw_or_claim() {
        // Negative detached validator inputs, not a live entry, quest or
        // saved card. No reward may be planned without the private witness.
        struct NoDraw;
        impl LootRandom for NoDraw {
            fn draw(&mut self, _kind: DrawKind, _min: i64, _max: i64) -> Result<i64, StoreError> {
                panic!("a missing current witness must never reach the draw")
            }
        }

        let row = CharacterRecord {
            id: 7,
            account_id: "detached-no-witness".into(),
            slot: 0,
            name: "detached".into(),
            level: 3,
            job: 9,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            account: crate::store::AccountRecord {
                id: row.account_id.clone(),
                password_hash: None,
                created: 0,
                other: Default::default(),
            },
            characters: vec![row.clone()],
            revision: 3,
            globals: json!({}),
        };
        let runtime = crate::room_loading::RoomRuntime {
            phase: "Dungeon".into(),
            dungeon_id: 3,
            siroco_chain_quest: 3146,
            dungeon_entered_at_ticks: 2,
            settlement_started: true,
            ..Default::default()
        };
        let cards = OrdinaryCardState::default();
        let context = OrdinarySettlementContext {
            runtime: &runtime,
            cards: &cards,
            current_owner: true,
            now: 0,
            now_ticks: 2,
            adventure_level: 1,
            remaining_fatigue: 0,
            fatigue_limit: 156,
            boosts: crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
            opal_active: false,
            activities_master_enabled: false,
            guild_present: false,
            guild_solo: false,
            store_ok: true,
        };
        assert!(persisted(&snapshot, &row).unwrap() == &row);
        assert!(runtime.story3146_terminal.is_none());
        assert!(matches!(
            plan46_story3146(&snapshot, &row, &[], &context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        assert!(matches!(
            verify_story3146_saved(&snapshot, &row, &runtime, true, &snapshot, &row, &cards),
            Err(StoreError::InvalidRecord)
        ));
        let mut stale = row.clone();
        stale.level += 1;
        assert!(matches!(
            plan46_story3146(&snapshot, &stale, &[], &context, &mut NoDraw),
            Err(StoreError::RevisionConflict)
        ));

        // The independent free-exit path likewise needs its actual settled
        // witness, not an ordinary return-location shape or raw runtime data.
        let mut exit_runtime = runtime.clone();
        exit_runtime.settlement_published = true;
        exit_runtime.pre_dungeon_town = 38;
        exit_runtime.pre_dungeon_area = 2;
        exit_runtime.pre_dungeon_x = 1;
        exit_runtime.pre_dungeon_y = 1;
        assert!(crate::story3145_exit::ordinary_story_return_location(
            &row,
            &exit_runtime
        ));

        let mut encoded = serde_json::to_value(&exit_runtime).unwrap();
        assert!(encoded.get("Story3146Settled").is_none());
        encoded["Story3146Settled"] = json!({"untrusted": true});
        let restored: crate::room_loading::RoomRuntime = serde_json::from_value(encoded).unwrap();
        assert!(restored.story3146_settled.is_none());
        let exit_context = CardClaimContext {
            runtime: &restored,
            cards: &cards,
            current_owner: true,
            now: 0,
            now_ticks: 2,
            mailbox: None,
            persisted_mailbox: None,
            asset_store_ok: true,
            reserve_store_ok: false,
            mail_store_ok: false,
            confirm_store_ok: false,
        };
        assert!(matches!(
            plan_exit_free_story3146(&snapshot, &row, &exit_context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        // A missing third-visit terminal or settled token is likewise
        // rejected before any draw or claim despite detached end flags.
        let third_runtime = crate::room_loading::RoomRuntime {
            dungeon_id: 6,
            siroco_chain_quest: 3147,
            ..runtime.clone()
        };
        let third_context = OrdinarySettlementContext {
            runtime: &third_runtime,
            ..context
        };
        assert!(matches!(
            plan46_story3147(&snapshot, &row, &[], &third_context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        let mut encoded = serde_json::to_value(&exit_runtime).unwrap();
        assert!(encoded.get("Story3147Settled").is_none());
        encoded["Story3147Settled"] = json!({"untrusted": true});
        let restored: crate::room_loading::RoomRuntime = serde_json::from_value(encoded).unwrap();
        assert!(restored.story3147_settled.is_none());
        let third_exit_context = CardClaimContext {
            runtime: &restored,
            ..exit_context
        };
        assert!(matches!(
            plan_exit_free_story3147(&snapshot, &row, &third_exit_context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        let fourth_runtime = crate::room_loading::RoomRuntime {
            dungeon_id: 9,
            siroco_chain_quest: 3148,
            ..runtime.clone()
        };
        let fourth_context = OrdinarySettlementContext {
            runtime: &fourth_runtime,
            ..context
        };
        assert!(matches!(
            plan46_story3148(&snapshot, &row, &[], &fourth_context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        let fourth_exit_runtime = crate::room_loading::RoomRuntime {
            dungeon_id: 9,
            siroco_chain_quest: 3148,
            ..exit_runtime.clone()
        };
        assert!(crate::story3145_exit::ordinary_story_return_location(
            &row,
            &fourth_exit_runtime
        ));
        let mut encoded = serde_json::to_value(&fourth_exit_runtime).unwrap();
        assert!(encoded.get("Story3148Settled").is_none());
        encoded["Story3148Settled"] = json!({"untrusted": true});
        let restored: crate::room_loading::RoomRuntime = serde_json::from_value(encoded).unwrap();
        assert!(restored.story3148_settled.is_none());
        let fourth_exit_context = CardClaimContext {
            runtime: &restored,
            ..exit_context
        };
        assert!(matches!(
            plan_exit_free_story3148(&snapshot, &row, &fourth_exit_context, &mut NoDraw),
            Err(StoreError::InvalidRecord)
        ));
        assert_eq!(snapshot.characters, vec![row]);
    }

    #[test]
    fn original_dungeon_six_clear_basis_not_first_story_basis() {
        // Fixed source metadata and numerical formula only; no row, entry,
        // clear receipt, access or asset is created.
        let ordinary = crate::ordinary3_settlement::clear_experience_for_dungeon(
            6,
            5,
            0,
            1,
            Default::default(),
        )
        .unwrap();
        assert_eq!(ordinary.basis, 3831);
        assert_eq!(ordinary.experience, 3831);
        let legacy = crate::ordinary3_settlement::clear_experience_for_dungeon(
            6,
            5,
            0,
            1,
            crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(legacy.experience, 4597);
    }
    #[test]
    fn original_dungeon_nine_clear_basis_is_independent() {
        let ordinary = crate::ordinary3_settlement::clear_experience_for_dungeon(
            9,
            8,
            0,
            1,
            Default::default(),
        )
        .unwrap();
        assert_eq!(ordinary.basis, 9369);
        assert_eq!(ordinary.experience, 9369);
        let legacy = crate::ordinary3_settlement::clear_experience_for_dungeon(
            9,
            8,
            0,
            1,
            crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(legacy.experience, 11242);
    }
    #[test]
    fn original_dungeon_seven_clear_basis_is_independent() {
        let ordinary = crate::ordinary3_settlement::clear_experience_for_dungeon(
            7,
            11,
            0,
            1,
            Default::default(),
        )
        .unwrap();
        assert_eq!(ordinary.basis, 15036);
        assert_eq!(ordinary.experience, 15036);
        let legacy = crate::ordinary3_settlement::clear_experience_for_dungeon(
            7,
            11,
            0,
            1,
            crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(legacy.experience, 18043);
    }
}
