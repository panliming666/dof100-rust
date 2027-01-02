//! Source C507/203 permanent account voucher and C1551 face playback.
use crate::{
    arad_catalog::AradCatalog,
    skins::{self, InstantEmotes},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
};
use dof100_wire::InventoryRow153;
use serde_json::Value;
use std::collections::BTreeSet;

const NAMES: [&str; 7] = [
    "库尔克拉表情",
    "阿格纳特-C表情",
    "萨克沙表情",
    "兰杜斯表情",
    "阿莫西斯塔斯表情",
    "奎因碧表情",
    "凯德拉赫表情",
];
pub(crate) fn face(item: i64) -> Option<i32> {
    (490020245..=490020251)
        .contains(&item)
        .then(|| 410000054 + (item - 490020245) as i32)
}
pub(crate) fn is_voucher_request(body: &[u8]) -> bool {
    body.len() == 19 && body[7..11] == 203u32.to_le_bytes()
}
const SLOT: &str = "请检查表情道具所在位置、数量和锁定状态";
const LEDGER: &str = "无法读取皮肤仓库，已保留道具";
const SAVE: &str = "登记失败，已保留道具，请稍后重试";
const STALE: &str = "角色记录已变化，请重新打开背包";

pub(crate) struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub row: CharacterRecord,
    pub emotes: Option<InstantEmotes>,
    pub slot: u16,
    pub list: u8,
    pub remaining: i64,
    pub item: i64,
    pub reason: String,
}
impl Outcome {
    pub fn ack(&self) -> Vec<u8> {
        let mut b = if self.prepared.is_some() {
            vec![1]
        } else {
            vec![0, 19, 0]
        };
        b.extend(self.slot.to_le_bytes());
        b.push(self.list);
        b.extend(203u32.to_le_bytes());
        b
    }
    pub fn inventory_packet(&self) -> Result<Vec<u8>, StoreError> {
        let state = self.row.state()?;
        let mut attrs = [0; 143];
        let slot = i32::from(self.slot);
        crate::inventory::apply_seal(&mut attrs, &state, slot);
        let mut core = InventoryRow153 {
            slot: self.slot,
            template: if self.remaining > 0 {
                self.item as u32
            } else {
                u32::MAX
            },
            quantity: self.remaining as u32,
            attributes: attrs,
        }
        .encode();
        crate::craft::NativeCraftView::read(&state)?.apply_core(&mut core, slot)?;
        let mut body = vec![0, 1, 0];
        body.extend(core);
        Ok(body)
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    body: &[u8],
    phase: &str,
    now: i64,
    selected_fixed_revision: Option<i64>,
) -> Result<Option<Outcome>, StoreError> {
    if !is_voucher_request(body) {
        return Ok(None);
    }
    let slot = u16::from_le_bytes([body[0], body[1]]);
    let key = i32::from(slot);
    let state = selected.state()?;
    let item = crate::tutorial_flags::inventory(&state, now)
        .iter()
        .find(|i| i.0 == key)
        .map_or(0, |i| i.1);
    let voucher = skins::vouchers::find(item);
    if item > 0 && face(item).is_none() && voucher.is_none() && !crate::campaign86::s_profile() {
        return Ok(None);
    }
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let old = skins::read_emotes(&snapshot.globals, &selected.account_id);
    let mut out = Outcome {
        prepared: None,
        row: selected.clone(),
        emotes: old,
        slot,
        list: body[2],
        remaining: 0,
        item,
        reason: String::new(),
    };
    if item == 0 {
        out.reason = "表情道具所在位置已变化".into();
        return Ok(Some(out));
    }
    if phase != "Town" {
        out.reason = "请在城镇或赛丽亚房间使用表情道具".into();
        return Ok(Some(out));
    }
    if body[2] != 0 || body[3..7] != [0; 4] || body[11..19] != [0; 8] {
        out.reason = "表情道具使用请求不完整，请重新打开背包".into();
        return Ok(Some(out));
    }
    let stale = || -> Result<bool, StoreError> {
        let Some(physical) = snapshot.characters.iter().find(|r| r.id == selected.id) else {
            return Ok(true);
        };
        if crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != selected_fixed_revision
        {
            return Ok(true);
        }
        let runtime = if selected.state_json == physical.state_json {
            crate::selection_switch::source_selected_runtime(&snapshot, selected)?
        } else {
            selected.clone()
        };
        let Ok(old) = crate::selection_switch::source_selected_physical(&snapshot, &runtime) else {
            return Ok(true);
        };
        Ok(&old != physical)
    };
    if stale()? {
        out.reason = STALE.into();
        return Ok(Some(out));
    }
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == selected.id)
        .ok_or(StoreError::InvalidRecord)?;
    let runtime = crate::selection_switch::source_selected_runtime(&snapshot, physical)?;
    let mut state = runtime.state()?;
    let stage = state["inventory_expansion_stage"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    if !(3..=8).contains(&key) && !(65..=96 + 8 * stage).contains(&key) {
        out.reason = SLOT.into();
        return Ok(Some(out));
    }
    let Some(emotes) = out.emotes.as_ref() else {
        out.reason = LEDGER.into();
        return Ok(Some(out));
    };
    if let Some(rule) = voucher {
        let mut projected = skins::read_emotes(&snapshot.globals, &selected.account_id)
            .ok_or(StoreError::InvalidRecord)?;
        match skins::vouchers::grant(rule, &mut state, &mut projected, now) {
            Some(true) => {}
            Some(false) => {
                out.reason = "已有该永久皮肤，已保留道具".into();
                return Ok(Some(out));
            }
            None => {
                out.reason = LEDGER.into();
                return Ok(Some(out));
            }
        }
    } else {
        let Some(skin) = face(item) else {
            out.reason = "未识别的皮肤券，已保留道具".into();
            return Ok(Some(out));
        };
        if emotes
            .account
            .as_ref()
            .is_some_and(|v| v.len() == usize::from(u16::MAX))
        {
            out.reason = LEDGER.into();
            return Ok(Some(out));
        }
        if emotes.account.as_ref().is_some_and(|v| v.contains(&skin)) {
            out.reason = "本账号已有这个表情，已保留道具".into();
            return Ok(Some(out));
        }
    }
    if ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|name| {
            state.get(name).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|v| v.contains_key(&key.to_string()))
            })
        })
    {
        out.reason = SLOT.into();
        return Ok(Some(out));
    }
    let mut items = crate::tutorial_flags::inventory(&state, now);
    if items.iter().filter(|i| i.0 == key).count() != 1 {
        out.reason = SLOT.into();
        return Ok(Some(out));
    }
    let Some(at) = items
        .iter()
        .position(|i| i.0 == key && i.1 == item && i.2 >= 1)
    else {
        out.reason = SLOT.into();
        return Ok(Some(out));
    };
    let remaining = items[at].2 - 1;
    if remaining == 0 {
        items.remove(at);
        for field in [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
        ] {
            if let Some(v) = state.get_mut(field).filter(|v| !v.is_null()) {
                let Some(m) = v.as_object_mut() else {
                    out.reason = SLOT.into();
                    return Ok(Some(out));
                };
                if m.get(&key.to_string()).is_some_and(|v| !v.is_null()) {
                    m.shift_remove(&key.to_string());
                }
            }
        }
    } else {
        items[at].2 = remaining;
    }
    if items.iter().map(|i| i.0).collect::<BTreeSet<_>>().len() != items.len() {
        out.reason = SAVE.into();
        return Ok(Some(out));
    }
    let Some(next) =
        crate::tutorial_flags::write_received_items(&runtime, state, &items, now, |_| None)?
    else {
        out.reason = SAVE.into();
        return Ok(Some(out));
    };
    let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
    let next = crate::selection_switch::commit_projection(&snapshot, physical, &next, now)?;
    match store.save_native_emote_stage(&snapshot, &next, item, now) {
        Ok(prepared) => {
            out.row = prepared.character.clone();
            out.emotes = skins::read_emotes(&prepared.snapshot.globals, &selected.account_id);
            out.prepared = Some(prepared);
            out.remaining = remaining;
            out.reason = if let Some(r) = voucher {
                let scope = if r.2 { "账号" } else { "角色" };
                let term = if r.3 == 0 {
                    "永久".into()
                } else {
                    format!("{}天", r.3)
                };
                format!("已登记到{scope}皮肤仓库，有效期{term}")
            } else {
                format!(
                    "{}已永久加入账号皮肤仓库，可在表情页设置快捷格",
                    NAMES[(item - 490020245) as usize]
                )
            };
        }
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            out.reason = SAVE.into()
        }
        Err(e) => return Err(e),
    }
    Ok(Some(out))
}
pub(crate) fn playback(
    store: &NativeMysqlStore,
    row: &CharacterRecord,
    phase: &str,
    body: &[u8],
    now: i64,
) -> Result<Option<Vec<u8>>, StoreError> {
    if body.len() != 4 || !matches!(phase, "Town" | "Dungeon") {
        return Ok(None);
    }
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(emotes) = skins::read_emotes(&snapshot.globals, &row.account_id) else {
        return Ok(None);
    };
    let views = skins::skin_packets_for(row, AradCatalog::pinned()?, Some(&emotes), 3..=3, now)?;
    let choice = &views[1].body[1..];
    if body == [0; 4] || !choice.chunks_exact(4).any(|id| id == body) {
        return Ok(None);
    }
    let mut packet = row.id.to_le_bytes().to_vec();
    packet.extend(body);
    Ok(Some(packet))
}

type SkinSelectionOutcome = (bool, Option<PreparedSessionCommand>, Option<Vec<u8>>);

/// Source C1565 persistent skin choices in all five categories.
pub(crate) fn select(
    store: &NativeMysqlStore,
    row: &CharacterRecord,
    ordinary_town: bool,
    body: &[u8],
    now: i64,
    selected_fixed_revision: Option<i64>,
) -> Result<SkinSelectionOutcome, StoreError> {
    let snapshot = store.account_snapshot(&row.account_id)?;
    let emotes = skins::read_emotes(&snapshot.globals, &row.account_id);
    let catalog = AradCatalog::pinned()?;
    let restore = skins::request_kind(body)
        .map(|kind| skins::selection_at(row, catalog, emotes.as_ref(), kind, now))
        .transpose()?;
    let denied = || Ok((false, None, restore.clone()));
    if !ordinary_town {
        return denied();
    }
    let Some((kind, ids)) = skins::validated_choice(row, catalog, body)? else {
        return denied();
    };
    if crate::campaign86::s_profile() {
        let rights = skins::vouchers::Rights::read(&row.state()?, emotes.as_ref(), now);
        if ids.iter().any(|id| !rights.permits(*id)) {
            return denied();
        }
    }
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
    else {
        return denied();
    };
    let runtime = if row.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, row)?
    } else {
        row.clone()
    };
    let Ok(old) = crate::selection_switch::source_selected_physical(&snapshot, &runtime) else {
        return denied();
    };
    if &old != physical {
        return denied();
    }
    let mut state = runtime.state()?;
    if state
        .get("skin_choices_cn")
        .is_some_and(|v| !v.is_null() && !v.is_object())
    {
        return denied();
    }
    if state.get("skin_choices_cn").is_none_or(Value::is_null) {
        state["skin_choices_cn"] = serde_json::json!({});
    }
    if crate::campaign86::s_profile() {
        skins::vouchers::retain_legacy(&mut state, emotes.as_ref());
    }
    state["skin_choices_cn"][kind.to_string()] = serde_json::json!(ids);
    let mut next = runtime.clone();
    next.state_json = state.to_string();
    if next.state_json == runtime.state_json {
        return Ok((
            true,
            None,
            Some(skins::selection_at(
                &next,
                catalog,
                emotes.as_ref(),
                kind,
                now,
            )?),
        ));
    }
    if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
        != selected_fixed_revision
    {
        return denied();
    }
    let next = crate::selection_switch::source_selected_physical(&snapshot, &next)?;
    let next = crate::selection_switch::commit_projection(&snapshot, physical, &next, now)?;
    match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => {
            let body = skins::selection_at(&saved.character, catalog, emotes.as_ref(), kind, now)?;
            Ok((true, Some(saved), Some(body)))
        }
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            denied()
        }
        Err(e) => Err(e),
    }
}
