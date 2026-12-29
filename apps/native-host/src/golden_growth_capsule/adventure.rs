//! The inner UpdateAdventureProgress reached by UseMonthlySupply. Its first
//! N1337 precedes the independent roster/challenge saves. This is deliberately
//! separate from the command wrapper's later SyncAdventureAfterCommand.
use crate::{
    adventure::NativeAdventureProfile,
    adventure_account::{account_challenges, normalized_account},
    adventure_session::{AdventureProgress, challenge_changes},
    arad_catalog::AradCatalog,
    arad_packets::AradOverview,
    arad_state::AradAccountState,
    challenges::ChallengeCatalog,
    entry_actor::{ActorContext, detailed_actor},
    ordinary3_session::OrdinarySessionState,
    store::{CharacterRecord, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}
fn account(state: &OrdinarySessionState, now: i64) -> Result<Value, StoreError> {
    normalized_account(
        state
            .snapshot
            .globals
            .get("AdventureAccounts")
            .and_then(|accounts| accounts.get(&state.character.account_id)),
        now,
    )
}
fn replace_account(state: &OrdinarySessionState, data: Value) -> Value {
    let mut globals = state.snapshot.globals.clone();
    globals["AdventureAccounts"][&state.character.account_id] = data;
    globals
}
/// Adoption callbacks with no packet are real state changes, including those
/// before a failed write. The caller must retain them rather than reverting
/// to its input snapshot. Only the final SendToSession actor write is caught.
pub fn publish(
    store: &NativeMysqlStore,
    state: &mut OrdinarySessionState,
    guild: (u32, u32),
    backpack_initialized: bool,
    mut clock: impl FnMut() -> Result<i64, StoreError>,
    mut publish: impl FnMut(&OrdinarySessionState, Option<EntryPacket>) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    if state.adventure.owner != state.character.id
        || state.character.account_id != state.snapshot.account.id
    {
        return Ok(false);
    }
    let now = clock()?;
    let progress = AdventureProgress::read(&state.snapshot, now)?;
    if progress == state.adventure.progress {
        return Ok(false);
    }
    let prior = state.adventure.progress.clone();
    let refresh = progress.points != prior.points
        || progress.level != prior.level
        || progress.glory != prior.glory
        || progress.coins != prior.coins;
    if progress.materials == prior.materials {
        publish(
            state,
            Some(packet(1337, progress.update_body(state.character.id))),
        )?;
        if !refresh {
            state.adventure.progress = progress;
            publish(state, None)?;
            return Ok(false);
        }
    }
    let before = state.character.clone();
    let now = clock()?;
    let refreshed =
        ChallengeCatalog::pinned()?.refresh_roster(&state.snapshot, now, AradCatalog::pinned()?)?;
    if refreshed.changed {
        let old = state.snapshot.globals["AdventureAccounts"].get(&state.character.account_id);
        let data = account_challenges(old, &refreshed.account, now)?;
        let globals = replace_account(state, data);
        let physical = state
            .snapshot
            .characters
            .iter()
            .find(|row| row.id == state.character.id)
            .ok_or_else(invalid)?;
        let saved = store.save_native_world_no_cera_delta_stage(
            &state.snapshot,
            physical,
            &globals,
            true,
        )?;
        state.snapshot = saved.snapshot;
        publish(state, None)?;
    }
    // The capsule's actual recipient has reached 95, so Source mastery is 0.
    // This is not a generic mastery-level reset for another command/recipient.
    state.adventure.mastery_level = 0;
    let was_pending = state.adventure.challenge_award_pending;
    state.adventure.challenge_award_pending = false;
    publish(state, None)?;
    let ids = super::challenge_claims::pending(&account(state, clock()?)?)?;
    for id in ids {
        let now = clock()?;
        let data = account(state, now)?;
        let grant = if state.runtime.phase == "Town"
            && crate::ordinary3_card_session::selected_matches_current(
                &state.snapshot,
                &state.character,
            )? {
            super::challenge_claims::plan(&data, &state.character, id, now)?
        } else {
            None
        };
        let Some(grant) = grant else {
            state.adventure.challenge_award_pending = true;
            publish(state, None)?;
            continue;
        };
        let data = account_challenges(Some(&data), &grant.account, now)?;
        let globals = replace_account(state, data);
        let physical = if grant.item.is_some() {
            let candidate = super::commit_candidate(&state.character, &grant.character, now)?;
            let mut physical =
                crate::selection_switch::source_selected_physical(&state.snapshot, &candidate)?;
            physical.state_json = crate::source_state_json::state(&physical.state()?)?;
            physical
        } else {
            state
                .snapshot
                .characters
                .iter()
                .find(|row| row.id == state.character.id)
                .ok_or_else(invalid)?
                .clone()
        };
        let saved = store.save_native_world_no_cera_delta_stage(
            &state.snapshot,
            &physical,
            &globals,
            true,
        )?;
        state.snapshot = saved.snapshot;
        if grant.item.is_some() {
            state.character = crate::selection_switch::source_selected_runtime(
                &state.snapshot,
                &saved.character,
            )?;
            state.runtime.accepted_quests = crate::quests::accepted_ids(&state.character.state()?)?;
        }
        publish(state, None)?;
    }
    let data = account(state, clock()?)?;
    state.adventure.last_challenge_state = data["ChallengeState"].as_str().unwrap_or("").to_owned();
    publish(state, None)?;
    if state.character != before && backpack_initialized && state.adventure.owner == before.id {
        inventory_changes(&before, &state.character, clock()?, |p| {
            publish(state, Some(p))
        })?;
        receipts(&before, &state.character, clock()?, |p| {
            publish(state, Some(p))
        })?;
    }
    if state.runtime.phase == "Town"
        && state.adventure.challenge_award_pending
        && backpack_initialized
        && !was_pending
    {
        publish(
            state,
            Some(packet(
                488,
                crate::town_entry::activity_body(
                    "冒险团挑战还有奖励未到账。请检查背包空间，回到城镇重新打开冒险团领取。",
                    false,
                )?,
            )),
        )?;
    }
    let body = ChallengeCatalog::pinned()?.notification1763(&data, false)?;
    for p in challenge_changes(&state.adventure.challenges, &body)? {
        publish(state, Some(p))?;
    }
    state.adventure.challenges = body;
    publish(state, None)?;
    let now = clock()?;
    let profile = NativeAdventureProfile::from_snapshot(&state.snapshot, now)?;
    let next = AdventureProgress::read(&state.snapshot, now)?;
    let level_changed =
        state.adventure.owner == state.character.id && state.adventure.progress.level != next.level;
    if state.adventure.owner != state.character.id
        || state.adventure.progress.materials != next.materials
    {
        publish(
            state,
            Some(packet(
                13,
                crate::inventory::arad_inventory_body(&next.materials)?,
            )),
        )?;
    }
    // RememberAdventure runs before N1331, even when that write fails.
    state.adventure.owner = state.character.id;
    state.adventure.day = account(state, now)?["LoginDay"]
        .as_i64()
        .and_then(|day| i32::try_from(day).ok())
        .ok_or_else(invalid)?;
    state.adventure.progress = next;
    publish(state, None)?;
    publish(
        state,
        Some(packet(1331, profile.info_body(state.character.id, false)?)),
    )?;
    if level_changed {
        let data = account(state, clock()?)?;
        let arad = AradAccountState::read_native(data["AradState"].as_str())?;
        let overview = AradOverview {
            state: &arad,
            characters: &state.snapshot.characters,
            team_level: i32::from(profile.level),
            team_coins: state.adventure.progress.coins,
            today: i32::try_from(
                dof100_domain::FatigueDay::from_unix_seconds(now).ordinal() + 719_162,
            )
            .map_err(|_| invalid())?,
            region: 99,
        };
        publish(state, Some(packet(1878, overview.skills()?)))?;
        let premium = crate::premium_state::PremiumView::read(
            &state.snapshot.globals,
            &state.character.account_id,
        )?;
        let actor = ActorContext {
            region: 99,
            channel: 14,
            adventure_name: &profile.name,
            adventure_level: profile.level,
            has_room: true,
            black_diamond: false,
            skill_contract: premium.skill_contract(clock()?),
            speech_standing: crate::social_state::standing(
                &state.snapshot.globals,
                &state.character.account_id,
                i32::from(state.character.id),
            )?,
            guild_id: guild.0,
            guild_group: guild.1,
        };
        let body = detailed_actor(&state.character, &actor, true, clock()?)?;
        // Source RefreshAdventureRoleLevelAsync calls SendToSessionAsync,
        // which catches IOException and leaves the durable/cache work intact.
        match publish(state, Some(packet(2, body))) {
            Err(StoreError::Unavailable) => return Ok(true),
            Err(error) => return Err(error),
            Ok(()) => {}
        }
    }
    Ok(false)
}

fn inventory_changes(
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    crate::classic_jar::publication::inventory(before, after, now, &mut send)
}
fn receipts(
    before: &CharacterRecord,
    after: &CharacterRecord,
    now: i64,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    let old = crate::period_inventory::effective_inventory(&before.state()?, now);
    if old.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != old.len() {
        return Err(invalid());
    }
    let next = crate::period_inventory::effective_inventory(&after.state()?, now);
    let mut groups: Vec<(String, i64, i64)> = vec![];
    for row in next {
        let prior = old
            .iter()
            .find(|prior| prior.0 == row.0 && prior.1 == row.1)
            .map_or(0, |prior| prior.2);
        let added = row.2 - prior;
        if added <= 0 {
            continue;
        }
        let tab = if (3..=8).contains(&row.0) {
            "快捷栏"
        } else {
            "消耗品栏"
        };
        if let Some(group) = groups.iter_mut().find(|g| g.0 == tab && g.1 == row.1) {
            group.2 += added;
        } else {
            groups.push((tab.to_owned(), row.1, added));
        }
    }
    if groups.len() == 1 {
        let (tab, item, count) = &groups[0];
        let text = format!("冒险团挑战 · {} ×{count} 已放入{tab}", prize_name(*item));
        for short in [false, true] {
            send(packet(488, crate::town_entry::activity_body(&text, short)?))?;
        }
    } else if !groups.is_empty() {
        let mut tabs = vec![];
        for (tab, _, _) in &groups {
            if !tabs.contains(tab) {
                tabs.push(tab.clone());
            }
        }
        for tab in &tabs {
            let mut line = String::new();
            for (_, item, count) in groups.iter().filter(|g| &g.0 == tab) {
                let part = format!("{} ×{count}", prize_name(*item));
                let proposed = if line.is_empty() {
                    part.clone()
                } else {
                    format!("{line}、{part}")
                };
                let prefix = format!("冒险团挑战 · 已放入{tab}  ");
                if !line.is_empty()
                    && prefix.encode_utf16().count()
                        + line.encode_utf16().count()
                        + part.encode_utf16().count()
                        > 52
                {
                    send(packet(
                        488,
                        crate::town_entry::activity_body(
                            &format!("冒险团挑战 · 已放入{tab}  {line}"),
                            false,
                        )?,
                    ))?;
                    line = part;
                } else {
                    line = proposed;
                }
            }
            if !line.is_empty() {
                send(packet(
                    488,
                    crate::town_entry::activity_body(
                        &format!("冒险团挑战 · 已放入{tab}  {line}"),
                        false,
                    )?,
                ))?;
            }
        }
        let total: i64 = groups.iter().map(|g| g.2).sum();
        let places = tabs.join("、");
        send(packet(
            488,
            crate::town_entry::activity_body(
                &format!("冒险团挑战 · 共 {total} 件已放入{places}，明细见消息栏"),
                true,
            )?,
        ))?;
    }
    Ok(())
}
fn prize_name(item: i64) -> String {
    match item {
        10315778 => "冥域时空的象征".to_owned(),
        10313632 | 10313646 | 10313647 | 10314805 | 10315159 | 10319324 | 10320166 => {
            "冒险团挑战达成奖励".to_owned()
        }
        490017496..=490017501 | 490017705..=490017716 => "冒险团挑战达成礼盒".to_owned(),
        _ => format!("物品 {item}"),
    }
}
