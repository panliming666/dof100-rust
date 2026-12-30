//! The isolated actual ordinary 3150 terminal settlement and free card.
//! Only a current independently committed terminal witness can enter; the
//! prior five receipts are historical comparisons, never live authorization.
use crate::{
    ordinary3_cards::{CardAssetCandidate, CardClaimContext, CardClaimPlan},
    ordinary3_combat::{DrawKind, LootRandom},
    ordinary3_pickup::{commit_candidate, item_update, receive_gear, wallet},
    ordinary3_settlement::{
        CardDraw, OrdinaryCardRound, OrdinaryCardState, OrdinarySettlementContext,
        OrdinarySettlementPlan, card_owners, clear_experience_for_dungeon, clear_reward,
        draw_round, play_result,
    },
    room_loading::RoomRuntime,
    store::{CharacterRecord, NativeAccountSnapshot, StoreError},
    story3150_entry::VerifiedStory3150Terminal,
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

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
fn card_key(current: i64) -> String {
    format!("card:{current}")
}

fn allowed_card(item: u32) -> Result<bool, StoreError> {
    crate::ordinary3_cards::validate_catalog()?;
    Ok(crate::ordinary3_cards::metadata()?["Items"]
        .as_array()
        .ok_or_else(invalid)?
        .iter()
        .any(|r| r["Item"].as_u64() == Some(u64::from(item))))
}

fn frozen_draw(
    cards: &OrdinaryCardState,
    row: &CharacterRecord,
    claimed: bool,
) -> Result<CardDraw, StoreError> {
    let round = cards.round.as_ref().ok_or_else(invalid)?;
    let free = cards.card_equipment;
    let paid = *round.paid_rewards.get(&0).ok_or_else(invalid)?;
    let gold = *round.gold.get(&0).ok_or_else(invalid)?;
    if round.members != [row.id]
        || round.rewards != BTreeMap::from([(0, free)])
        || round.paid_rewards != BTreeMap::from([(0, paid)])
        || round.gold != BTreeMap::from([(0, gold)])
        || !round.daybreak_counts.is_empty()
        || !round.hope_counts.is_empty()
        || !round.field_card_mail.is_empty()
        || !round.published_raid_loot.is_empty()
        || !round.paid_owners.is_empty()
        || cards.paid_card_index >= 0
        || cards.paid_card_revealed
        || !(170..=23000).contains(&gold)
        || !allowed_card(free)?
        || !allowed_card(paid)?
        || if claimed {
            !cards.free_card_claimed
                || !cards.card_layout_ready
                || !(0..4).contains(&cards.free_card_index)
                || cards.auto_card_due_ticks != 0
                || round.free_owners != BTreeMap::from([(cards.free_card_index, 0)])
        } else {
            cards.free_card_claimed || cards.free_card_index >= 0 || !round.free_owners.is_empty()
        }
    {
        return Err(invalid());
    }
    Ok(CardDraw { free, paid, gold })
}

fn exact_saved(
    before: &NativeAccountSnapshot,
    old: &CharacterRecord,
    after: &NativeAccountSnapshot,
    new: &CharacterRecord,
    globals: &Value,
) -> Result<bool, StoreError> {
    let mut expected = before.characters.clone();
    let index = expected.iter().position(|r| r == old).ok_or_else(invalid)?;
    expected[index] = new.clone();
    Ok(
        after.revision == before.revision.checked_add(1).ok_or_else(invalid)?
            && after.characters == expected
            && after.globals == *globals
            && before.account.id == after.account.id
            && before.account.created == after.account.created
            && before.account.password_hash == after.account.password_hash
            && before.account.other == after.account.other,
    )
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3150Settled {
    terminal: VerifiedStory3150Terminal,
    previous: i64,
    current: i64,
    revision: i64,
    row: Value,
    draw: CardDraw,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VerifiedStory3150Claimed {
    settled: VerifiedStory3150Settled,
    revision: i64,
    row: Value,
}

impl VerifiedStory3150Settled {
    fn pending_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(runtime.story3150_settled.as_ref() == Some(self)
            && runtime.story3150_claimed.is_none()
            && runtime.settlement_published
            && snapshot.revision == self.revision
            && serde_json::to_value(row).map_err(|_| invalid())? == self.row
            && self
                .terminal
                .retained_runtime(snapshot, row, runtime, current_owner)?
            && frozen_draw(&runtime.cards, row, false)? == self.draw)
    }
}
impl VerifiedStory3150Claimed {
    pub(super) fn matches_current(
        &self,
        snapshot: &NativeAccountSnapshot,
        row: &CharacterRecord,
        runtime: &RoomRuntime,
        current_owner: bool,
    ) -> Result<bool, StoreError> {
        Ok(runtime.story3150_claimed.as_ref() == Some(self)
            && runtime.story3150_settled.as_ref() == Some(&self.settled)
            && runtime.settlement_published
            && snapshot.revision == self.revision
            && serde_json::to_value(row).map_err(|_| invalid())? == self.row
            && self
                .settled
                .terminal
                .retained_runtime(snapshot, row, runtime, current_owner)?
            && frozen_draw(&runtime.cards, row, true)? == self.settled.draw
            && crate::story3150_archive::reselect_archive_observed(
                &row.state()?,
                row.job,
                row.level,
            ))
    }
}

/// Original C46, no implicit additional quest/card/grant or special run.
/// The source draw is prepared once by the current server, retained by the
/// executor even if its single physical clear CAS fails.
pub(super) fn plan46(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    body: &[u8],
    context: &OrdinarySettlementContext<'_>,
    random: &mut impl LootRandom,
) -> Result<OrdinarySettlementPlan, StoreError> {
    let runtime = context.runtime;
    let terminal = runtime.story3150_terminal.as_ref().ok_or_else(invalid)?;
    if !terminal.matches_current(snapshot, row, runtime, context.now, context.current_owner)?
        || runtime.story3150_settled.is_some()
        || runtime.story3150_claimed.is_some()
        || body.len() != 16
        || runtime.entry_pet_serial != 0
        || runtime.pet_fatigue_paid != 0
        || context.activities_master_enabled
        || context.guild_present
        || context.opal_active
        || !context.boosts.reward_grade
        || context.boosts.black_diamond
        || context.boosts.fruit
        || context.boosts.assault
        || context.boosts.joann
        || context.cards.card_layout_ready
        || context.cards.card_scroll_ready
        || context.cards != &runtime.cards
    {
        return Err(invalid());
    }
    let state = row.state()?;
    let previous = state["story_clear_entry"].as_i64().ok_or_else(invalid)?;
    let current = runtime.dungeon_entered_at_ticks;
    if !crate::story3150_archive::terminal_ready_observed(
        &state, row.job, row.level, previous, current,
    ) {
        return Err(invalid());
    }
    let award = clear_experience_for_dungeon(
        8,
        row.level,
        runtime.dungeon_difficulty,
        context.adventure_level,
        context.boosts,
    )?;
    if award.experience == 0 {
        return Err(invalid());
    }
    let mut cards = context.cards.clone();
    if cards.round.is_none() {
        if cards.card_equipment != 0 {
            return Err(invalid());
        }
        let draw = draw_round(row.level, 0, random)?;
        cards.card_equipment = draw.free;
        cards.round = Some(OrdinaryCardRound::solo(row.id, draw));
    }
    let draw = frozen_draw(&cards, row, false)?;
    if !crate::ordinary3_settlement::current_level_card_item(row.level, draw.free)?
        || !crate::ordinary3_settlement::current_level_card_item(row.level, draw.paid)?
        || !(u32::from(row.level) * 170..=u32::from(row.level) * 230).contains(&draw.gold)
    {
        return Err(invalid());
    }
    let total = row
        .effective_experience()?
        .checked_add(u64::from(award.experience))
        .ok_or_else(invalid)?;
    let level = dof100_domain::native_level_progression::level_for_experience(total);
    let mut candidate = crate::premium_reconcile::grant_growth_experience(row, total, level)?;
    let mut next = candidate.state()?;
    next["pending_story_cards"] = json!({(card_key(current)):{"item":draw.free,"gold":draw.gold}});
    next["story_clear_entry"] = json!(current);
    if !crate::story3150_archive::after_clear_save(
        &state,
        &next,
        (row.job, row.level, level),
        previous,
        current,
        &draw,
    ) {
        return Err(invalid());
    }
    candidate.state_json = next.to_string();
    let globals = crate::story3150_globals::clear_globals(snapshot, row, context.now)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    let character = crate::selection_switch::source_selected_runtime(&projected, &candidate)?;
    let mut next_runtime = runtime.clone();
    next_runtime.cards = cards.clone();
    next_runtime.settlement_published = context.store_ok;
    let mut packets = Vec::new();
    if context.store_ok {
        let elapsed = context
            .now_ticks
            .saturating_sub(current)
            .div_euclid(10_000)
            .clamp(0, i64::from(i32::MAX)) as u32;
        packets.push(packet(0, 34, play_result(row.id, elapsed, body[10])));
        packets.push(crate::tutorial_combat::experience_packet(
            &character, &globals,
        )?);
        packets.push(packet(0, 35, clear_reward(award.experience, draw)?));
        let quests = crate::quests::NativeQuestCatalog::pinned()?;
        let source = crate::inventory::runtime_row(&projected, &candidate, context.now)?;
        packets.push(packet(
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
        if level > row.level {
            let premium = crate::premium_state::PremiumView::read(&globals, &row.account_id)?;
            packets.push(packet(
                0,
                19,
                crate::skills::skill19_body(
                    &character,
                    crate::skills::NativeTpCatalog::pinned()?,
                    premium.skill_contract(context.now),
                )?,
            ));
            let events = BTreeSet::new();
            packets.push(packet(
                0,
                21,
                quests
                    .entry_view(
                        &source,
                        &crate::quests::QuestEnvironment {
                            visible_events: &events,
                            sanctuary_week: -1,
                        },
                    )?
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
        packets.push(packet(0, 36, fatigue));
    }
    Ok(OrdinarySettlementPlan {
        globals,
        character,
        runtime: next_runtime,
        cards,
        packets,
        candidate: Some(candidate),
        candidate_globals: Some(projected.globals),
        requires_save: true,
        save_failed: !context.store_ok,
        last_mastery_experience: None,
    })
}

/// Actual post-clear witness is minted only after the exact current row and
/// owner globals successfully commit. The persisted card is the original
/// live frozen draw, never a prepared input or historical card.
pub(super) fn verify_clear_saved(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    after: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    now: i64,
) -> Result<VerifiedStory3150Settled, StoreError> {
    let terminal = runtime.story3150_terminal.as_ref().ok_or_else(invalid)?;
    if !terminal.matches_current(before, row, runtime, now, current_owner)?
        || runtime.story3150_settled.is_some()
        || runtime.story3150_claimed.is_some()
    {
        return Err(invalid());
    }
    let old = row.state()?;
    let previous = old["story_clear_entry"].as_i64().ok_or_else(invalid)?;
    let current = runtime.dungeon_entered_at_ticks;
    let draw = frozen_draw(&runtime.cards, row, false)?;
    let globals = crate::story3150_globals::clear_globals(before, row, now)?;
    if !exact_saved(before, row, after, candidate, &globals)?
        || !crate::story3150_archive::after_clear_save(
            &old,
            &candidate.state()?,
            (row.job, row.level, candidate.level),
            previous,
            current,
            &draw,
        )
    {
        return Err(invalid());
    }
    Ok(VerifiedStory3150Settled {
        terminal: terminal.clone(),
        previous,
        current,
        revision: after.revision,
        row: serde_json::to_value(candidate).map_err(|_| invalid())?,
        draw,
    })
}

/// Source C42 automatic one free-card reveal only; no paid card, ground
/// pickup, random item replacement, full-bag mail or new reservation.
pub(super) fn plan_free_card(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &CardClaimContext<'_>,
    random: &mut impl LootRandom,
) -> Result<CardClaimPlan, StoreError> {
    let runtime = context.runtime;
    let settled = runtime.story3150_settled.as_ref().ok_or_else(invalid)?;
    if !settled.pending_current(snapshot, row, runtime, context.current_owner)?
        || context.cards != &runtime.cards
    {
        return Err(invalid());
    }
    let draw = settled.draw;
    let state = row.state()?;
    let key = card_key(settled.current);
    let before_projection = crate::inventory::runtime_row(snapshot, row, context.now)?;
    let before = crate::tutorial_flags::inventory(&before_projection.state()?, context.now);
    let gold = i32::try_from(draw.gold).map_err(|_| invalid())?;
    let balance = wallet(&state, "gold")
        .checked_add(gold)
        .ok_or_else(invalid)?;
    let Some(mut next) = receive_gear(snapshot, row, i64::from(draw.free), context.now)? else {
        return Err(invalid());
    };
    if next["pending_story_cards"] != state["pending_story_cards"] {
        return Err(invalid());
    }
    next.as_object_mut()
        .ok_or_else(invalid)?
        .remove("pending_story_cards");
    if next["dungeon_reward_receipts"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(key, json!(true))
        .is_some()
    {
        return Err(invalid());
    }
    next["gold"] = json!(balance);
    if !crate::story3150_archive::after_card_claim(
        &state,
        &next,
        row.job,
        row.level,
        settled.previous,
        settled.current,
        &draw,
    ) {
        return Err(invalid());
    }
    let candidate = commit_candidate(snapshot, row, next, context.now)?;
    let globals = crate::story3150_globals::card_globals(snapshot, row, draw.gold, context.now)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    let character = crate::selection_switch::source_selected_runtime(&projected, &candidate)?;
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
    let card = i32::try_from(random.draw(DrawKind::NextMax, 0, 4)?).map_err(|_| invalid())?;
    if !(0..4).contains(&card) {
        return Err(invalid());
    }
    let mut out = CardClaimPlan {
        globals: snapshot.globals.clone(),
        character: row.clone(),
        stored_character: row.clone(),
        runtime: runtime.clone(),
        cards: context.cards.clone(),
        packets: vec![],
        asset_candidate: Some(CardAssetCandidate {
            character: candidate.clone(),
            globals: globals.clone(),
        }),
        reserve_candidate: None,
        mail_candidate: None,
        confirm_candidate: None,
        persisted_document: None,
        runtime_document: None,
    };
    if !context.asset_store_ok {
        return Ok(out);
    }
    out.character = character;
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

/// Actual saved free-card asset receipt must match the previous pending
/// owner draw. No new authority is available on a failed CAS.
pub(super) fn verify_card_saved(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    runtime: &RoomRuntime,
    current_owner: bool,
    saved: (&NativeAccountSnapshot, &CharacterRecord, &RoomRuntime),
    now: i64,
) -> Result<VerifiedStory3150Claimed, StoreError> {
    let (after, candidate, claimed_runtime) = saved;
    let settled = runtime.story3150_settled.as_ref().ok_or_else(invalid)?;
    if !settled.pending_current(before, row, runtime, current_owner)?
        || !settled
            .terminal
            .retained_runtime(after, candidate, claimed_runtime, current_owner)?
        || claimed_runtime.story3150_settled.as_ref() != Some(settled)
        || claimed_runtime.story3150_claimed.is_some()
        || frozen_draw(&claimed_runtime.cards, candidate, true)? != settled.draw
        || !exact_saved(
            before,
            row,
            after,
            candidate,
            &crate::story3150_globals::card_globals(before, row, settled.draw.gold, now)?,
        )?
        || !crate::story3150_archive::after_card_claim(
            &row.state()?,
            &candidate.state()?,
            row.job,
            row.level,
            settled.previous,
            settled.current,
            &settled.draw,
        )
    {
        return Err(invalid());
    }
    Ok(VerifiedStory3150Claimed {
        settled: settled.clone(),
        revision: after.revision,
        row: serde_json::to_value(candidate).map_err(|_| invalid())?,
    })
}

/// Genuine claimed current source card has already committed, so ordinary
/// cleared return is source zero-write. Never reuse another story's archive
/// or treat an incomplete/pending current visit as cleared.
pub(super) fn prepare_exit(
    store: &crate::store::NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &crate::ordinary3_exit::Ordinary3ExitContext<'_, '_>,
    cache: Option<&crate::town_rest::TownRestCache>,
    monotonic: impl FnMut() -> Result<i64, StoreError>,
) -> Result<crate::ordinary3_exit_session::OrdinaryExitStep, StoreError> {
    let runtime = context.runtime;
    let claimed = runtime.story3150_claimed.as_ref().ok_or_else(invalid)?;
    if !context.selected
        || !context.current_owner
        || context.pending_clear
        || context.unclaimed_free_card
        || runtime.pre_dungeon_town != 38
        || runtime.pre_dungeon_area != 2
        || runtime.pre_dungeon_x <= 0
        || runtime.pre_dungeon_y <= 0
        || runtime.pre_dungeon_dir > 7
        || runtime.in_login_room
        || !claimed.matches_current(snapshot, row, runtime, context.current_owner)?
    {
        return Err(invalid());
    }
    let live = store.account_snapshot(&row.account_id)?;
    if live.revision != snapshot.revision
        || live.globals != snapshot.globals
        || live.characters != snapshot.characters
        || live.account.id != snapshot.account.id
        || live.account.created != snapshot.account.created
        || live.account.password_hash != snapshot.account.password_hash
        || live.account.other != snapshot.account.other
        || !claimed.matches_current(&live, row, runtime, context.current_owner)?
    {
        return Err(StoreError::RevisionConflict);
    }
    let planned = crate::ordinary3_exit::plan_after_card_attempt(&live, row, &[], context)?;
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
    let step = crate::ordinary3_exit_session::prepare_exit_after_card_attempt(
        store,
        &live,
        row,
        &[],
        context,
        cache,
        monotonic,
    )?;
    if step.character != *row
        || step.runtime != planned.runtime
        || step.snapshot.revision != live.revision
        || step.snapshot.characters != live.characters
        || step.snapshot.globals != live.globals
        || step.snapshot.account.id != live.account.id
        || step.snapshot.account.created != live.account.created
        || step.snapshot.account.password_hash != live.account.password_hash
        || step.snapshot.account.other != live.account.other
        || step.rest_failed.is_some()
        || step.title_failed.is_some()
        || step.reset_tick.is_some()
    {
        return Err(invalid());
    }
    Ok(step)
}

/// Bound the pre-clear experience by the actual admitted route. Its first
/// real event occurs below Lv17 and only 26 registered enemies may die;
/// one Lv14 actor and 25 Lv15 actors use the original double ordinary XP.
fn max_preclear_experience() -> Result<u64, StoreError> {
    let maximum = |monster| -> Result<u64, StoreError> {
        let mut value = 0u64;
        for level in 13..70 {
            value = value.max(
                u64::from(crate::tutorial_combat::monster_experience(
                    monster, level, 0,
                )?)
                .saturating_mul(2)
                .min(u64::from(u32::MAX)),
            );
        }
        Ok(value)
    };
    let entry = dof100_domain::native_level_progression::experience_for_level(17)
        .map_err(|_| invalid())?
        .checked_sub(1)
        .ok_or_else(invalid)?;
    let ordinary = maximum(15)?.checked_mul(25).ok_or_else(invalid)?;
    let overlay = maximum(14)?;
    entry
        .checked_add(ordinary)
        .and_then(|v| v.checked_add(overlay))
        .ok_or_else(invalid)
}

/// Invert only the original current-route legacy reward-grade C46 award.
/// The source group has levels 1..40. This is a read-only compatibility
/// proof of the persisted post-clear Exp/Level, not a rewritten role.
fn preclear_candidates(row: &CharacterRecord) -> Result<Vec<(u8, u8, u64)>, StoreError> {
    let state = row.state()?;
    let post = row.effective_experience()?;
    if row.job != 9
        || !(13..70).contains(&row.level)
        || state["exp"].as_u64() != Some(post)
        || state["level"].as_u64() != Some(u64::from(row.level))
        || dof100_domain::native_level_progression::level_for_experience(post) != row.level
    {
        return Ok(vec![]);
    }
    let maximum = max_preclear_experience()?;
    let mut result = Vec::new();
    for adventure in 1..=40u8 {
        let award = clear_experience_for_dungeon(
            8,
            row.level,
            0,
            i32::from(adventure),
            crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
        )?;
        let Some(prior) = post.checked_sub(u64::from(award.experience)) else {
            continue;
        };
        let level = dof100_domain::native_level_progression::level_for_experience(prior);
        if award.experience > 0 && prior <= maximum && (13..=row.level).contains(&level) {
            result.push((level, adventure, prior));
        }
    }
    Ok(result)
}

fn draw_matches_level(
    level: u8,
    pending: crate::story3150_archive::PendingStory3150,
) -> Result<bool, StoreError> {
    Ok(
        crate::ordinary3_settlement::current_level_card_item(level, pending.item)?
            && (u32::from(level) * 170..=u32::from(level) * 230).contains(&pending.gold),
    )
}

/// The current persisted account gives the same original team level for
/// exactly its inferred pre-clear physical Exp. Do not infer authority from
/// an arbitrary old known item or a different owner's roster. No candidate
/// is saved; only the pure team-balance calculation sees the cloned Exp.
fn inferred_preclear_level(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<Option<u8>, StoreError> {
    if snapshot.account.id != row.account_id
        || snapshot
            .characters
            .iter()
            .any(|r| r.account_id != row.account_id)
        || snapshot
            .characters
            .iter()
            .filter(|r| r.id == row.id)
            .count()
            != 1
        || !snapshot.characters.iter().any(|r| r == row)
    {
        return Ok(None);
    }
    let mut proven = BTreeSet::new();
    for (level, adventure, prior) in preclear_candidates(row)? {
        let mut before = row.clone();
        before.level = level;
        let mut state = row.state()?;
        state["level"] = json!(level);
        state["exp"] = json!(prior);
        before.state_json = state.to_string();
        let mut roster = snapshot.characters.clone();
        let index = roster.iter().position(|r| r == row).ok_or_else(invalid)?;
        roster[index] = before;
        if crate::adventure::team_level(crate::adventure::team_balance(
            &snapshot.globals,
            &row.account_id,
            &roster,
        )?) == adventure
        {
            proven.insert((level, adventure, prior));
        }
    }
    if proven.len() != 1 {
        return Ok(None);
    }
    Ok(proven.first().map(|&(level, _, _)| level))
}

fn current_pending_level_proven(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    pending: crate::story3150_archive::PendingStory3150,
) -> Result<bool, StoreError> {
    let Some(level) = inferred_preclear_level(snapshot, row)? else {
        return Ok(false);
    };
    draw_matches_level(level, pending)
}

/// The only persisted card recovery admitted here is the source-observed
/// current 3150 reservation, with its exact canonical older five-card archive.
/// Ordinary card item validity is read-only; no generic reservation opens.
pub(super) fn valid_pending_card_archive(row: &CharacterRecord) -> Result<bool, StoreError> {
    let Some(pending) =
        crate::story3150_archive::pending_recovery_observed(&row.state()?, row.job, row.level)
    else {
        return Ok(false);
    };
    if !allowed_card(pending.item)? {
        return Ok(false);
    }
    for (level, _, _) in preclear_candidates(row)? {
        if draw_matches_level(level, pending)? {
            return Ok(true);
        }
    }
    Ok(false)
}

pub(super) struct RecoveryPlan {
    pub(super) character: CharacterRecord,
    pub(super) globals: Value,
    pub(super) packets: Vec<EntryPacket>,
}

/// Actual C4 TownBurst source bag-reservation recovery. The original durable
/// own reservation is not a live terminal witness and cannot grant a clear,
/// regenerate a draw, or consume another visit. This planner is invoked
/// only after current actor registration, on the exact physical owner row.
/// Full-bag source mail fallback is deliberately not represented here; retain
/// the pending card without changing assets or preventing town selection.
pub(super) fn plan_pending_recovery(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<RecoveryPlan>, StoreError> {
    if row.account_id != snapshot.account.id || !snapshot.characters.iter().any(|r| r == row) {
        return Err(StoreError::RevisionConflict);
    }
    let state = row.state()?;
    let Some(pending) =
        crate::story3150_archive::pending_recovery_observed(&state, row.job, row.level)
    else {
        return Ok(None);
    };
    if !allowed_card(pending.item)? || !current_pending_level_proven(snapshot, row, pending)? {
        // Keep the physical pending reservation and permit town selection.
        // This exact current-route recovery has no generic legacy fallback.
        return Ok(None);
    }
    let before_projection = crate::inventory::runtime_row(snapshot, row, now)?;
    let before = crate::tutorial_flags::inventory(&before_projection.state()?, now);
    let Some(mut next) = receive_gear(snapshot, row, i64::from(pending.item), now)? else {
        return Ok(None);
    };
    if next["pending_story_cards"] != state["pending_story_cards"] {
        return Err(invalid());
    }
    next.as_object_mut()
        .ok_or_else(invalid)?
        .remove("pending_story_cards");
    if next["dungeon_reward_receipts"]
        .as_object_mut()
        .ok_or_else(invalid)?
        .insert(card_key(pending.current), json!(true))
        .is_some()
    {
        return Err(invalid());
    }
    let gold = i32::try_from(pending.gold).map_err(|_| invalid())?;
    let balance = wallet(&state, "gold")
        .checked_add(gold)
        .ok_or_else(invalid)?;
    next["gold"] = json!(balance);
    if !crate::story3150_archive::after_recovery_card(&state, &next, row.job, row.level, pending) {
        return Err(invalid());
    }
    let character = commit_candidate(snapshot, row, next, now)?;
    let globals = crate::story3150_globals::card_globals(snapshot, row, pending.gold, now)?;
    let mut projected = snapshot.clone();
    projected.globals = globals.clone();
    let logical = crate::inventory::runtime_row(&projected, &character, now)?;
    let after = crate::tutorial_flags::inventory(&logical.state()?, now);
    let added = after
        .iter()
        .filter(|entry| !before.contains(entry))
        .collect::<Vec<_>>();
    if !before.iter().all(|entry| after.contains(entry)) || added.len() != 1 {
        return Err(invalid());
    }
    let (slot, item, count) = *added[0];
    if item != i64::from(pending.item) || count != 1 {
        return Err(invalid());
    }
    // GameServer.SendQuestInventoryChangesAsync: changed N14 item followed
    // by the wallet, no live N71 tile, N35, draw or notification of a clear.
    let mut packets = vec![packet(
        0,
        14,
        item_update(
            &logical.state()?,
            slot,
            item,
            count,
            crate::repair_catalog::max_durability(pending.item)?,
        )?,
    )];
    let mut wallet_packet = vec![0; 156];
    wallet_packet[1] = 1;
    wallet_packet[9..13].copy_from_slice(&(balance as u32).to_le_bytes());
    packets.push(packet(0, 14, wallet_packet));
    Ok(Some(RecoveryPlan {
        character,
        globals,
        packets,
    }))
}

pub(super) fn verify_pending_recovered(
    before: &NativeAccountSnapshot,
    row: &CharacterRecord,
    after: &NativeAccountSnapshot,
    candidate: &CharacterRecord,
    now: i64,
) -> Result<bool, StoreError> {
    let state = row.state()?;
    let Some(pending) =
        crate::story3150_archive::pending_recovery_observed(&state, row.job, row.level)
    else {
        return Ok(false);
    };
    Ok(allowed_card(pending.item)?
        && current_pending_level_proven(before, row, pending)?
        && exact_saved(
            before,
            row,
            after,
            candidate,
            &crate::story3150_globals::card_globals(before, row, pending.gold, now)?,
        )?
        && crate::story3150_archive::after_recovery_card(
            &state,
            &candidate.state()?,
            row.job,
            row.level,
            pending,
        ))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn current_pending_card_requires_unique_original_preclear_level_and_pair() {
        let mut prior = CharacterRecord {
            id: 1,
            account_id: "detached-owner".into(),
            slot: 0,
            name: "detached".into(),
            level: 14,
            job: 9,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let prior_exp = dof100_domain::native_level_progression::experience_for_level(14).unwrap();
        prior.state_json = json!({"level":14,"exp":prior_exp}).to_string();
        let account = crate::store::AccountRecord {
            id: prior.account_id.clone(),
            created: 1,
            password_hash: None,
            other: Default::default(),
        };
        let mut snapshot = NativeAccountSnapshot {
            revision: 1,
            globals: json!({}),
            account,
            characters: vec![prior.clone()],
        };
        let adventure = crate::adventure::team_level(
            crate::adventure::team_balance(
                &snapshot.globals,
                &prior.account_id,
                &snapshot.characters,
            )
            .unwrap(),
        );
        let award = clear_experience_for_dungeon(
            8,
            prior.level,
            0,
            i32::from(adventure),
            crate::ordinary3_settlement::ClearBoosts {
                reward_grade: true,
                ..Default::default()
            },
        )
        .unwrap();
        let post = prior_exp + u64::from(award.experience);
        let mut row = prior.clone();
        row.level = dof100_domain::native_level_progression::level_for_experience(post);
        let source = crate::ordinary3_settlement::metadata().unwrap();
        let pool = source["CardPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Level"] == prior.level)
            .unwrap();
        let item = u32::try_from(pool["Items"][0].as_u64().unwrap()).unwrap();
        let gold = u32::from(prior.level) * 170;
        row.state_json=json!({
            "level":row.level,"exp":post,"tutorial_finished":true,"accepted_quests":[3150],
            "completed_quests":[3145,4873,3157,3054,3146,3147,3148,4875,3149],
            "wisdom_map_ready":{"3150":true},"npc_quest_ready":{},"story_clear_entry":60,
            "dungeon_reward_receipts":{"card:10":true,"card:20":true,"pickup:20:1":true,"card:30":true,"pickup:30:2":true,"card:40":true,"pickup:40:3":true,"card:50":true,"pickup:50:1":true},
            "pending_story_cards":{"card:60":{"item":item,"gold":gold}}
        }).to_string();
        snapshot.characters = vec![row.clone()];
        let pending = crate::story3150_archive::pending_recovery_observed(
            &row.state().unwrap(),
            row.job,
            row.level,
        )
        .unwrap();
        assert_eq!(inferred_preclear_level(&snapshot, &row).unwrap(), Some(14));
        assert!(
            valid_pending_card_archive(&row).unwrap()
                && current_pending_level_proven(&snapshot, &row, pending).unwrap()
        );
        let high_pool = source["CardPools"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["Level"] == 70)
            .unwrap();
        let high = high_pool["Items"]
            .as_array()
            .unwrap()
            .iter()
            .find_map(|v| {
                let id = u32::try_from(v.as_u64()?).ok()?;
                (!crate::ordinary3_settlement::current_level_card_item(prior.level, id).ok()?)
                    .then_some(id)
            })
            .unwrap();
        assert!(allowed_card(high).unwrap());
        for bad in [
            crate::story3150_archive::PendingStory3150 {
                item: high,
                ..pending
            },
            crate::story3150_archive::PendingStory3150 {
                gold: 23000,
                ..pending
            },
        ] {
            assert!(!current_pending_level_proven(&snapshot, &row, bad).unwrap());
            let mut invalid_row = row.clone();
            let mut state = row.state().unwrap();
            state["pending_story_cards"]["card:60"] = json!({"item":bad.item,"gold":bad.gold});
            invalid_row.state_json = state.to_string();
            assert!(!valid_pending_card_archive(&invalid_row).unwrap());
        }
        let mut invalid_row = row.clone();
        let mut state = row.state().unwrap();
        state["pending_story_cards"]["card:60"]["slot"] = json!(9);
        invalid_row.state_json = state.to_string();
        assert!(!valid_pending_card_archive(&invalid_row).unwrap());
        state = row.state().unwrap();
        state["exp"] = json!(0);
        invalid_row.state_json = state.to_string();
        assert!(!valid_pending_card_archive(&invalid_row).unwrap());
        let mut wrong_owner = snapshot.clone();
        wrong_owner.account.id = "another-owner".into();
        assert!(!current_pending_level_proven(&wrong_owner, &row, pending).unwrap());
    }
}
