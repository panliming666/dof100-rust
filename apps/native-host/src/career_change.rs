//! The source's ordinary C777 low-level career conversion.
use crate::{
    premium_reconcile::ReconcileCatalog,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use dof100_domain::native_awakening_source_metadata::raw_awakening_profile;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const PRICES: [i32; 10] = [
    0, 100113, 133484, 177979, 237305, 316406, 421875, 562500, 750000, 1000000,
];
const COUNT: &str = "low_level_career_changes";
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn count(state: &Value) -> i32 {
    state
        .get(COUNT)
        .and_then(Value::as_i64)
        .and_then(|n| i32::try_from(n).ok())
        .unwrap_or(0)
        .max(0)
}
pub(crate) fn price_index(row: &CharacterRecord) -> Result<u8, StoreError> {
    Ok(count(&row.state()?).min(i32::from(i8::MAX)) as u8)
}
pub(crate) fn count1141(row: &CharacterRecord) -> Result<Vec<u8>, StoreError> {
    Ok(vec![price_index(row)?, 0, 0, 0, 0, 0])
}
fn grow(state: &Value) -> Result<u8, StoreError> {
    state
        .get("grow_type")
        .map_or(Some(0), Value::as_i64)
        .and_then(|n| u8::try_from(n).ok())
        .ok_or_else(invalid)
}
fn expert_skill(id: u32) -> bool {
    (191..=194).contains(&id)
}
fn rebuild(row: &CharacterRecord, target: u8) -> Result<Option<Vec<[u32; 3]>>, StoreError> {
    let catalog = ReconcileCatalog::pinned()?;
    let prior = crate::skills::learned_skills(row)?;
    let old = grow(&row.state()?)?;
    let initial = catalog.initial(row.job, old, i32::from(row.level))?;
    if prior.iter().any(|&(id, _, _)| {
        !expert_skill(id)
            && !initial.iter().any(|s| s.id == id as i32)
            && catalog.definition(row.job, id as i32, old).is_none()
    }) {
        return Ok(None);
    }
    let mut free = catalog.initial(row.job, target, i32::from(row.level))?;
    if free.is_empty() {
        return Ok(None);
    }
    let mut next = Vec::new();
    let mut used = BTreeSet::new();
    for (id, rank, slot) in prior.iter().copied().filter(|r| expert_skill(r.0)) {
        if slot > 254 || !used.insert(slot) {
            return Ok(None);
        }
        next.push([id, rank, slot]);
    }
    for skill in &free {
        if let Some((_, _, slot)) = prior.iter().find(|r| r.0 == skill.id as u32)
            && *slot <= 254
            && used.insert(*slot)
        {
            next.push([skill.id as u32, skill.rank as u32, *slot]);
        }
    }
    free.sort_by_key(|s| s.slot);
    for skill in free {
        let id = skill.id as u32;
        if next.iter().any(|r| r[0] == id) {
            continue;
        }
        let mut slot = skill.slot as u32;
        if used.contains(&slot) {
            let active = catalog
                .definition(row.job, skill.id, target)
                .is_some_and(|def| def.active);
            let Some(available) = (0..14)
                .find(|n| active && !used.contains(n))
                .or_else(|| (102..=254).find(|n| !used.contains(n)))
            else {
                return Ok(None);
            };
            slot = available;
        }
        if slot > 254 || !used.insert(slot) {
            return Ok(None);
        }
        next.push([id, skill.rank as u32, slot]);
    }
    if next.len() > usize::from(u8::MAX) {
        return Ok(None);
    }
    next.sort_by_key(|r| r[0]);
    Ok(Some(next))
}

fn plan(
    row: &CharacterRecord,
    branch: u8,
    growth_contract: bool,
    now: i64,
) -> Result<Result<CharacterRecord, String>, StoreError> {
    let reject = |reason: &str| Ok(Err(reason.to_owned()));
    let mut state = row.state()?;
    let old = grow(&state)?;
    let catalog = ReconcileCatalog::pinned()?;
    if !(1..=69).contains(&row.level)
        || matches!(row.job, 9 | 10)
        || old & 15 == 0
        || old >> 4 > 1
        || !catalog.has_branch(row.job, old & 15)
    {
        return reject("转职变更仅限 1～69 级已转职的角色。");
    }
    if !(1..=5).contains(&branch)
        || branch == old & 15
        || !catalog.has_branch(row.job, branch)
        || old >> 4 == 1 && raw_awakening_profile(row.job, branch, 1).is_err()
    {
        return reject("请选择当前角色系的其他转职。");
    }
    let target = old & 0xf0 | branch;
    if state
        .get("level_acc_select_job_mail")
        .and_then(Value::as_i64)
        .is_some_and(|mail| mail == i64::from(old & 15))
    {
        return reject("请先领取成长活动的转职奖励。");
    }
    let used = count(&state);
    let fee = PRICES[(used as usize).min(PRICES.len() - 1)];
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    if gold < fee {
        return reject(&format!(
            "本次转职变更需要 {fee} 金币，当前持有 {gold} 金币。"
        ));
    }
    let Some(skills) = rebuild(row, target)? else {
        return reject("技能栏状态异常，请整理后再试。");
    };
    state["grow_type"] = json!(target);
    state[COUNT] = json!(used.saturating_add(1));
    state["gold"] = json!(gold - fee);
    state["skills"] = json!(skills);
    state["sp_spent"] = json!(0);
    let mut next = row.clone();
    next.state_json = state.to_string();
    for (actor_slot, item) in crate::roster::equipment_for_client(&row.state()?, now)? {
        let position = match actor_slot {
            12 => 11,
            24 => 25,
            _ => continue,
        };
        if item > 0
            && !crate::skill_switch_projection::can_put_on(
                &next,
                i64::from(item),
                position,
                growth_contract,
            )?
        {
            return reject(if position == 25 {
                "请先取下副武器。"
            } else {
                "新职业不能使用当前武器，请先取下。"
            });
        }
    }
    // This initial ordinary route does not establish the source's RuneBook
    // CanWear catalog; equipped stones/runes stay out of scope.
    let (_, runes) = crate::medal_rune::actor_rows_and_runes(&row.state()?)?;
    if !crate::medal_rune::worn_rows(&row.state()?)?.is_empty()
        || runes.first().is_some_and(|&n| n != 0)
    {
        return reject("请先取下原职业的护石和符文。");
    }
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let before_state = row.state()?;
    let active = crate::quests::accepted_ids(&before_state)?;
    let done = quests.effective_completed(row)?.into_iter().collect();
    for quest in &active {
        if quests.character_eligible_state(row, &before_state, *quest, &active, &done)?
            && !quests.character_eligible_state(&next, &state, *quest, &active, &done)?
        {
            return reject(&format!("请先处理原职业任务 #{quest}。"));
        }
    }
    Ok(Ok(next))
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn failure(code: u8, reason: Option<&str>) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = vec![packet(1, 777, vec![0, code, 0])];
    if let Some(reason) = reason {
        crate::mailbox_commands::activity(&mut packets, &format!("{reason}未扣金币。"), true)?;
    }
    Ok(packets)
}
pub(crate) struct Result777 {
    pub saved: Option<crate::store::PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
pub(crate) struct Scope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub body: &'a [u8],
    pub now: i64,
}
/// Current online owner and exact physical row are rechecked by the same
/// compare-and-save as other native character commands.
pub(crate) fn execute(
    store: &crate::store::NativeMysqlStore,
    scope: Scope<'_>,
) -> Result<Result777, StoreError> {
    let fail = |code, reason: Option<&str>| -> Result<Result777, StoreError> {
        Ok(Result777 {
            saved: None,
            packets: failure(code, reason)?,
        })
    };
    let Some(row) = scope
        .row
        .filter(|row| scope.current && scope.account == Some(row.account_id.as_str()))
    else {
        return fail(7, None);
    };
    if scope.body.len() != 15 || scope.body[14] > 1 {
        return fail(7, None);
    }
    if scope.phase != "Town" {
        return fail(20, Some("请在城镇中变更转职。"));
    }
    if row
        .state()?
        .get("blade_song")
        .is_some_and(|v| v.is_object() && v.get("converted").and_then(Value::as_bool) != Some(true))
    {
        return fail(20, Some("当前活动角色还不能变更转职。"));
    }
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        let contract = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?
            .active(22, scope.now);
        let next = match plan(row, scope.body[13], contract, scope.now)? {
            Ok(next) => next,
            Err(reason) => return fail(20, Some(&reason)),
        };
        let saved = store.save_native_character_no_cera_delta_stage(&snapshot, &next)?;
        Ok(Result777 {
            saved: Some(saved),
            packets: Vec::new(),
        })
    })();
    match attempt {
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            fail(20, Some("角色状态已变化，请重新进入角色后再试。"))
        }
        answer => answer,
    }
}

pub(crate) fn success_packets(
    snapshot: &crate::store::NativeAccountSnapshot,
    before: &CharacterRecord,
    row: &CharacterRecord,
    actor: &crate::entry_actor::ActorContext<'_>,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = Vec::new();
    let old_gold = crate::ordinary3_pickup::wallet(&before.state()?, "gold");
    let gold = crate::ordinary3_pickup::wallet(&row.state()?, "gold");
    if old_gold != gold {
        let body = dof100_wire::GoldWallet14::new(gold as u32)
            .map_err(|_| invalid())?
            .encode()
            .to_vec();
        packets.push(packet(0, 14, body));
    }
    packets.push(packet(
        0,
        2,
        crate::entry_actor::scene_actor(row, actor, now)?,
    ));
    packets.push(packet(
        0,
        2,
        crate::entry_actor::detailed_actor(row, actor, true, now)?,
    ));
    for body in crate::medal_rune::worn_updates(row)? {
        packets.push(packet(0, 14, body));
    }
    packets.push(packet(
        0,
        19,
        crate::skills::skill19_body(
            row,
            crate::skills::NativeTpCatalog::pinned()?,
            actor.skill_contract,
        )?,
    ));
    packets.push(packet(1, 777, vec![1, 0, 0, 0, 0, price_index(row)?]));
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let loadout = crate::skill_switch_projection::active_switch(row, now, premium.active(22, now))?;
    packets.push(packet(
        0,
        1361,
        crate::skill_switch_projection::inventory_body(&loadout)?,
    ));
    let runtime = crate::inventory::runtime_row(snapshot, row, now)?;
    let quests = crate::quests::NativeQuestCatalog::pinned()?;
    let env = crate::quests::QuestEnvironment {
        visible_events: &BTreeSet::new(),
        sanctuary_week: -1,
    };
    packets.push(packet(
        0,
        21,
        quests
            .entry_view(&runtime, &env)?
            .available_quest21()
            .to_vec(),
    ));
    let progress = crate::quest_progress::NativeQuestProgressView::new(
        &runtime,
        quests,
        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
        now,
    )?;
    let active = progress.active561()?;
    let empty = active == [0; 4];
    packets.push(packet(0, 561, active));
    if empty {
        packets.push(EntryPacket {
            class: 0,
            opcode: 342,
            body: quests.completed342_body(&runtime)?,
            compressed: true,
        });
    }
    Ok(packets)
}

/// The source HeroChanged hook re-evaluates the account's owned Arad roster
/// after the real character save. Return the two publications from this
/// candidate; the caller commits it before sending either packet.
pub(crate) fn refresh_arad_heroes(
    snapshot: &crate::store::NativeAccountSnapshot,
    now: i64,
) -> Result<(Value, Vec<EntryPacket>), StoreError> {
    let mut next = snapshot.clone();
    next.globals = crate::adventure_day::arad_globals(snapshot, now, None)?;
    let data = crate::adventure_account::normalized_account(
        next.globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&next.account.id)),
        now,
    )?;
    let state = crate::arad_state::AradAccountState::read_native(data["AradState"].as_str())?;
    let progress = crate::adventure_session::AdventureProgress::read(&next, now)?;
    let view = crate::arad_packets::AradOverview {
        state: &state,
        characters: &next.characters,
        team_level: i32::from(progress.level),
        team_coins: progress.coins,
        today: crate::journey::service_day(now)?,
        // The native host's ordinary owner overview currently uses region 0.
        region: 0,
    };
    let catalog = crate::arad_catalog::AradCatalog::pinned()?;
    let packets = vec![
        packet(0, 1880, view.members(catalog, true, false)?),
        packet(0, 1879, view.presets()?),
    ];
    Ok((next.globals, packets))
}

/// Source role-change dispatch refreshes the owned adventure profile even
/// when ordinary EXP and level do not change.
pub(crate) fn after_career_command(
    snapshot: &crate::store::NativeAccountSnapshot,
    row: &CharacterRecord,
    context: &crate::adventure_session::AdventureCommandContext<'_>,
) -> Result<crate::adventure_session::AdventureCommandPlan, StoreError> {
    let mut next = snapshot.clone();
    let refreshed = crate::challenges::ChallengeCatalog::pinned()?.refresh_roster(
        &next,
        context.now,
        crate::arad_catalog::AradCatalog::pinned()?,
    )?;
    if refreshed.changed {
        let previous = next
            .globals
            .get("AdventureAccounts")
            .and_then(|v| v.get(&row.account_id));
        next.globals["AdventureAccounts"][&row.account_id] =
            crate::adventure_account::account_challenges(
                previous,
                &refreshed.account,
                context.now,
            )?;
    }
    let mut post = crate::adventure_session::after_tutorial_command(&next, row, context)?;
    if !post
        .packets
        .iter()
        .any(|p| p.class == 0 && p.opcode == 1331)
    {
        next.globals = post.globals.clone();
        let profile = crate::adventure::NativeAdventureProfile::from_snapshot(&next, context.now)?;
        post.packets
            .push(packet(0, 1331, profile.info_body(row.id, false)?));
    }
    Ok(post)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn row(level: u8, grow: u8, gold: i32) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "career-fixture".into(),
            slot: 0,
            favorite_slot: 0,
            name: "fixture".into(),
            level,
            job: 0,
            state_json: json!({
                "grow_type": grow,
                "accepted_quests": [],
                "completed_quests": [3145],
                "gold": gold,
                "sp_spent": 500
            })
            .to_string(),
            other: BTreeMap::new(),
        }
    }
    #[test]
    fn normal_fee_and_skill_reset_are_one_candidate() {
        let before = row(30, 1, 150000);
        let first = plan(&before, 2, false, 0).unwrap().unwrap();
        let fs = first.state().unwrap();
        assert_eq!(fs["gold"], 150000);
        assert_eq!(fs["grow_type"], 2);
        assert_eq!(fs[COUNT], 1);
        assert_eq!(fs["sp_spent"], 0);
        assert_eq!(fs["completed_quests"], json!([3145]));
        assert!(fs["skills"].as_array().is_some_and(|rows| !rows.is_empty()));
        let second = plan(&first, 3, false, 0).unwrap().unwrap();
        let s = second.state().unwrap();
        assert_eq!(s["gold"], 49887);
        assert_eq!(s[COUNT], 2);
        assert_eq!(count1141(&second).unwrap(), vec![2, 0, 0, 0, 0, 0]);
        assert!(plan(&second, 1, false, 0).unwrap().is_err());
        assert!(plan(&second, 3, false, 0).unwrap().is_err());
        assert_eq!(before.state().unwrap()["gold"], 150000);
    }
    #[test]
    fn gates_and_fee_cap() {
        for row in [
            row(70, 1, 1000000),
            row(30, 0, 1000000),
            row(30, 33, 1000000),
        ] {
            assert!(plan(&row, 2, false, 0).unwrap().is_err());
        }
        let mut pending = row(30, 1, 1000000);
        let mut state = pending.state().unwrap();
        state["level_acc_select_job_mail"] = json!(1);
        pending.state_json = state.to_string();
        assert!(plan(&pending, 2, false, 0).unwrap().is_err());
        let mut capped = row(30, 1, 1000000);
        let mut state = capped.state().unwrap();
        state[COUNT] = json!(i32::MAX);
        capped.state_json = state.to_string();
        let result = plan(&capped, 2, false, 0).unwrap().unwrap();
        assert_eq!(result.state().unwrap()["gold"], 0);
        assert_eq!(result.state().unwrap()[COUNT], i32::MAX);
        assert_eq!(price_index(&result).unwrap(), 127);
    }
}
