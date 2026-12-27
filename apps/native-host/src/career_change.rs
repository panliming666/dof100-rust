//! Original low-level class change C777, ordinary Town only. Weapon and
//! quest conflicts use pinned source catalogs; special event, offhand and
//! talisman states remain conservatively outside this admitted slice.
use crate::{
    entry_actor::{ActorContext, detailed_actor, scene_actor},
    premium_reconcile::{ReconcileCatalog, low_career_skills},
    quest_abandon::ConfiguredQuestActivity,
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::NativeQuestCatalog,
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::{Value, json};
pub struct CareerScope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub authority: Option<&'a RequestedRoster>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub current_owner: bool,
    pub body: &'a [u8],
    pub now: i64,
    pub guild: (u32, u32),
    pub activity: &'a ConfiguredQuestActivity,
    pub audience: crate::branch_command::BranchAudience,
    pub adventure: Option<&'a crate::adventure_session::AdventureSession>,
}
pub struct CareerResult {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
const PRICES: [i32; 10] = [
    0, 100113, 133484, 177979, 237305, 316406, 421875, 562500, 750000, 1000000,
];
const STALE: &str = "角色状态已变化，请重新进入角色后再试。";
const INVALID_SKILLS: &str = "技能栏状态异常，请整理后再试。";
fn count(state: &Value) -> i32 {
    state
        .get("low_level_career_changes")
        .and_then(Value::as_i64)
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .max(0)
}
pub fn price_index(row: &CharacterRecord) -> Result<u8, StoreError> {
    Ok(count(&row.state()?).min(127) as u8)
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn invalid() -> CareerResult {
    CareerResult {
        saved: None,
        packets: vec![packet(1, 777, vec![0, 7, 0])],
    }
}
fn denied(reason: &str) -> Result<CareerResult, StoreError> {
    let text = format!("{reason}未扣金币。");
    let bytes = VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID)
        .map_err(|_| StoreError::InvalidRecord)?
        .encode_text(&text)
        .map_err(|_| StoreError::InvalidRecord)?;
    let mut packets = vec![packet(1, 777, vec![0, 20, 0])];
    for kind in [2, 3] {
        let mut body = vec![kind];
        body.extend((bytes.len() as u32).to_le_bytes());
        body.extend(&bytes);
        packets.push(packet(0, 488, body));
    }
    Ok(CareerResult {
        saved: None,
        packets,
    })
}
enum Plan {
    Save(CharacterRecord),
    Deny(String),
}
fn deny(reason: &str) -> Plan {
    Plan::Deny(reason.to_owned())
}
pub(crate) fn plan(
    row: &CharacterRecord,
    branch: u8,
    now: i64,
    contract: bool,
) -> Result<Result<CharacterRecord, String>, StoreError> {
    let p = plan_inner(row, branch, now, contract)?;
    Ok(match p {
        Plan::Save(r) => Ok(r),
        Plan::Deny(s) => Err(s),
    })
}
fn plan_inner(
    row: &CharacterRecord,
    branch: u8,
    now: i64,
    contract: bool,
) -> Result<Plan, StoreError> {
    let state = row.state()?;
    let old = crate::skills::normalized_grow(row)?;
    let data = ReconcileCatalog::pinned()?;
    if !(1..=69).contains(&row.level)
        || matches!(row.job, 9 | 10)
        || old & 15 == 0
        || old >> 4 > 1
        || !data.has_branch(row.job, old & 15)
    {
        return Ok(deny("转职变更仅限 1～69 级已转职的角色。"));
    }
    if !(1..=5).contains(&branch)
        || branch == old & 15
        || !data.has_branch(row.job, branch)
        || old >> 4 == 1
            && dof100_domain::native_awakening_source_metadata::raw_awakening_profile(
                row.job, branch, 1,
            )
            .is_err()
    {
        return Ok(deny("请选择当前角色系的其他转职。"));
    }
    if state
        .get("level_acc_select_job_mail")
        .and_then(Value::as_i64)
        .is_some_and(|b| b > 0 && b == i64::from(old & 15))
    {
        return Ok(deny("请先领取成长活动的转职奖励。"));
    }
    let n = count(&state);
    let price = PRICES[(n as usize).min(PRICES.len() - 1)];
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    if gold < price {
        return Ok(deny(&format!(
            "本次转职变更需要 {price} 金币，当前持有 {gold} 金币。"
        )));
    }
    let Some(mut next) = low_career_skills(row, (old & 0xf0) | branch)? else {
        return Ok(deny(INVALID_SKILLS));
    };
    let mut candidate = next.state()?;
    candidate["gold"] = json!(gold - price);
    candidate["low_level_career_changes"] = json!(n.saturating_add(1));
    next.state_json = candidate.to_string();
    // Explicit supported weapons, never allow an unknown or off-hand through.
    let known = crate::skill_switch_projection::SkillSwitchCatalog::pinned()?;
    for equip in state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let Some(slot) = equip.get(0).and_then(Value::as_i64) else {
            continue;
        };
        let item = equip.get(1).and_then(Value::as_i64).unwrap_or(0);
        if item <= 0 || crate::craft::growth_expired(&state, 65536 + slot as i32, item, now) {
            continue;
        }
        if slot == 25 {
            return Ok(deny("请先取下副武器。"));
        }
        if slot == 11
            && (known.known_equipment_range(item).is_none()
                || !crate::skill_switch_projection::can_put_on(&next, item, 11, contract)?)
        {
            return Ok(deny("新职业不能使用当前武器，请先取下。"));
        }
    }
    if state
        .get("worn_talisman")
        .and_then(Value::as_array)
        .is_some_and(|s| !s.is_empty())
        || state
            .get("talisman_inventory")
            .and_then(Value::as_array)
            .is_some_and(|s| {
                s.iter().any(|r| {
                    r.get(0)
                        .and_then(Value::as_i64)
                        .is_some_and(|v| (320..=328).contains(&v))
                })
            })
    {
        return Ok(deny("请先取下原职业的护石和符文。"));
    }
    let quests = NativeQuestCatalog::pinned()?;
    let accepted = crate::quests::accepted_ids(&state)?;
    let completed = quests.effective_completed(row)?.into_iter().collect();
    for id in &accepted {
        if quests.character_eligible_state(row, &state, *id, &accepted, &completed)?
            && !quests.character_eligible_state(&next, &candidate, *id, &accepted, &completed)?
        {
            return Ok(deny(&format!("请先处理原职业任务 #{id}。")));
        }
    }
    Ok(Plan::Save(next))
}
fn packets(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    old_gold: i32,
    scope: &CareerScope<'_>,
) -> Result<Vec<EntryPacket>, StoreError> {
    let profile = crate::adventure::NativeAdventureProfile::from_snapshot(snapshot, scope.now)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let actor = ActorContext {
        region: 99,
        channel: 14,
        adventure_name: &profile.name,
        adventure_level: profile.level,
        has_room: true,
        black_diamond: false,
        skill_contract: premium.skill_contract(scope.now),
        speech_standing: crate::social_state::standing(
            &snapshot.globals,
            &row.account_id,
            i32::from(row.id),
        )?,
        guild_id: scope.guild.0,
        guild_group: scope.guild.1,
    };
    let state = row.state()?;
    let gold = crate::ordinary3_pickup::wallet(&state, "gold");
    let mut out = Vec::new();
    if old_gold != gold {
        out.push(packet(
            0,
            14,
            dof100_wire::GoldWallet14::new(gold as u32)
                .map_err(|_| StoreError::InvalidRecord)?
                .encode()
                .to_vec(),
        ));
    }
    out.extend([
        packet(0, 2, scene_actor(row, &actor, scope.now)?),
        packet(0, 2, detailed_actor(row, &actor, true, scope.now)?),
        packet(
            0,
            19,
            crate::skills::skill19_body(
                row,
                crate::skills::NativeTpCatalog::pinned()?,
                premium.skill_contract(scope.now),
            )?,
        ),
        packet(1, 777, vec![1, 0, 0, 0, 0, price_index(row)?]),
        packet(
            0,
            1361,
            crate::skill_switch_projection::inventory_body(
                &crate::skill_switch_projection::active_switch(
                    row,
                    scope.now,
                    premium.active(22, scope.now),
                )?,
            )?,
        ),
    ]);
    let catalog = NativeQuestCatalog::pinned()?;
    out.push(packet(
        0,
        21,
        catalog
            .entry_view(row, &scope.activity.view())?
            .available_quest21()
            .to_vec(),
    ));
    let active = NativeQuestProgressView::new(
        row,
        catalog,
        NativeQuestProgressCatalog::pinned()?,
        scope.now,
    )?
    .active561()?;
    let empty = active == [0, 0, 0, 0];
    out.push(packet(0, 561, active));
    // The source generic N561 sender expands an empty active list with N342.
    if empty {
        out.push(EntryPacket {
            class: 0,
            opcode: 342,
            body: catalog.completed342_body(row)?,
            compressed: true,
        });
    }
    Ok(out)
}
pub fn execute(
    store: &NativeMysqlStore,
    scope: CareerScope<'_>,
) -> Result<CareerResult, StoreError> {
    let Some(row) = scope
        .selected
        .filter(|r| scope.current_owner && scope.account == Some(r.account_id.as_str()))
    else {
        return Ok(invalid());
    };
    if scope.body.len() != 15 || scope.body[14] > 1 {
        return Ok(invalid());
    }
    if scope.phase != "Town" {
        return denied("请在城镇中变更转职。");
    }
    let logical = scope.authority.map_or(row, |a| &a.row);
    let state = logical.state()?;
    if state.get("blade_song").is_some_and(Value::is_object) {
        return denied("当前活动角色还不能变更转职。");
    }
    let snapshot = store.account_snapshot(&row.account_id)?;
    let premium = crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)?;
    let planned = match plan(
        logical,
        scope.body[13],
        scope.now,
        premium.active(22, scope.now),
    )? {
        Ok(p) => p,
        Err(reason) => return denied(&reason),
    };
    if scope.audience != crate::branch_command::BranchAudience::Solo
        || logical.state_json.contains("\"skill_switch_cn\"")
        || scope.adventure.is_none()
    {
        return denied(STALE);
    }
    let old_gold = crate::ordinary3_pickup::wallet(&state, "gold");
    let attempt = (|| {
        let before = snapshot
            .characters
            .iter()
            .find(|r| r.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        if fixed_view_revision(&snapshot, &row.account_id)?
            != scope.authority.and_then(|a| a.fixed_revision)
            || source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let next = commit_projection(
            &snapshot,
            before,
            &source_selected_physical(&snapshot, &planned)?,
            scope.now,
        )?;
        crate::branch_command::prospective_adventure(
            &snapshot,
            &next,
            scope.adventure.ok_or(StoreError::RevisionConflict)?,
            scope.now,
            true,
        )?;
        let mut candidate = snapshot.clone();
        *candidate
            .characters
            .iter_mut()
            .find(|r| r.id == row.id)
            .ok_or(StoreError::RevisionConflict)? = next.clone();
        packets(
            &candidate,
            &source_selected_runtime(&candidate, &next)?,
            old_gold,
            &scope,
        )?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => Ok(CareerResult {
            packets: packets(
                &saved.snapshot,
                &source_selected_runtime(&saved.snapshot, &saved.character)?,
                old_gold,
                &scope,
            )?,
            saved: Some(saved),
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            denied(STALE)
        }
        Err(e) => Err(e),
    }
}

/// Source direct C777 send boundary. A failed core write (including the
/// N561/N342 pair) stops before the later Adventure SQL stage.
pub(crate) fn publish_core(
    packets: Vec<EntryPacket>,
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in &packets {
        send(packet)?;
    }
    Ok(())
}
