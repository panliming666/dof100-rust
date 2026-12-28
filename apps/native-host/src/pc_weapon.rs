//! Standalone local PC-room weapon rentals. The grade is supplied exclusively
//! by the native host's existing factory policy, never a client field.
use crate::{
    craft::{CraftState, NativeCraftView},
    pc_rewards::PcRewardGrade,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const WEAPONS: &[&[i64]] = &[
    &[401000096, 401010090, 401020087, 401030098, 401040087],
    &[402000085, 402010086, 402020086, 402030083, 402040079],
    &[404000083, 404010084, 404020079, 404030083, 404040081],
    &[406000078, 406010076, 406020087, 406030087, 406040085],
    &[408000083, 408010081, 408020077, 408030081, 408040082],
    &[404000083, 404010084, 404020079, 404030083, 404040081],
    &[409000080, 409010081, 409030055, 409040098],
    &[402000085, 402010086, 402020086, 402030083, 402040079],
    &[406000078, 406010076, 406020087, 406030087, 406040085],
    &[401000096, 401010090, 401020087, 401030098, 401040087],
    &[406000078, 406010076, 406020087, 406030087, 406040085],
    &[401000096, 401010090, 401020087, 401030098, 401040087],
    &[401000096, 401010090, 401020087, 401030098],
    &[414000088, 414010084, 414020068, 414030058],
    &[408000083, 408010081, 408020077, 408030081, 408040082],
    &[416000051, 416010049, 416020049, 416030049],
];
pub(crate) fn weapon(job: u8, choice: u8) -> Option<i64> {
    WEAPONS
        .get(usize::from(job))?
        .get(usize::from(choice))
        .copied()
}
fn standalone(item: i64) -> bool {
    WEAPONS.iter().any(|row| row.contains(&item))
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn reset(now: i64) -> Result<i64, StoreError> {
    dof100_domain::FatigueDay::from_unix_seconds(now)
        .ordinal()
        .checked_add(1)
        .and_then(|d| d.checked_mul(86400))
        .and_then(|d| d.checked_sub(7200))
        .ok_or_else(invalid)
}
const ROOM: &str = "请在城镇中租赁武器";
const GRADE: &str = "需要传说或史诗网吧特权";
const REQUEST: &str = "请选择一把网吧武器";
const OPTION: &str = "请在网吧武器租赁中选择本职业的一把武器";
const STALE: &str = "租赁记录已变化，请重新打开租赁窗口";
const SAME: &str = "当前已租赁这把武器，请在装备栏或穿戴栏查看";
const LOCKED: &str = "请先解锁原网吧租赁武器";
const FULL: &str = "请在装备栏留出一格，原网吧武器已保留";
const SAVE: &str = "租赁未保存，请重新选择武器";
const SUCCESS: &str = "网吧武器已放入装备栏，下次早 6 点回收。换租将收回原租赁武器。";

fn worn(state: &Value, now: i64) -> Result<Vec<(i32, i64)>, StoreError> {
    if state.get("equipment").is_some_and(|v| !v.is_array()) {
        return Err(invalid());
    }
    let mut rows = Vec::new();
    for row in state
        .get("equipment")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        let row = row
            .as_array()
            .filter(|x| x.len() == 2)
            .ok_or_else(invalid)?;
        let slot = row[0]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .filter(|s| (0..=25).contains(s) || *s == 32)
            .ok_or_else(invalid)?;
        let item = row[1]
            .as_i64()
            .filter(|i| *i > 0 && *i <= i64::from(u32::MAX))
            .ok_or_else(invalid)?;
        if !crate::craft::growth_expired(state, 65536 + slot, item, now) {
            rows.push((slot, item))
        }
    }
    Ok(rows)
}
pub(crate) fn plan(
    scope: &NativeAccountSnapshot,
    physical: &CharacterRecord,
    grade: PcRewardGrade,
    choice: u8,
    now: i64,
) -> Result<Result<CharacterRecord, &'static str>, StoreError> {
    if !grade.has_reward() {
        return Ok(Err(GRADE));
    }
    let Some(item) = weapon(physical.job, choice)
        .filter(|_| physical.level >= 1 && now > 0 && physical.account_id == scope.account.id)
    else {
        return Ok(Err(OPTION));
    };
    let row = crate::selection_switch::source_selected_runtime(scope, physical)?;
    let original = row.state()?;
    let mut root = original.clone();
    let mut gear = worn(&original, now)?;
    let mut bag = crate::period_inventory::effective_inventory(&original, now);
    let craft = NativeCraftView::read(&original)?;
    let old: Vec<_> = craft
        .states
        .iter()
        .filter(|(_, entry)| standalone(entry.item) && entry.growth_until > now)
        .collect();
    if old.len() > 1
        || bag.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != bag.len()
        || gear.iter().map(|r| r.0).collect::<BTreeSet<_>>().len() != gear.len()
    {
        return Ok(Err(STALE));
    }
    for (&key, entry) in old {
        if !(3..131072).contains(&key)
            || !entry.no_disassembly
            || !entry.no_epic_exchange
            || entry.privilege_lease != 0
        {
            return Ok(Err(STALE));
        }
        if entry.item == item {
            return Ok(Err(SAME));
        }
        if crate::tutorial_flags::locked(&original, key) {
            return Ok(Err(LOCKED));
        }
        let removed = if key >= 65536 {
            let before = gear.len();
            gear.retain(|r| *r != (key - 65536, entry.item));
            before - gear.len()
        } else {
            let before = bag.len();
            bag.retain(|r| *r != (key, entry.item, 1));
            before - bag.len()
        };
        if removed != 1
            || !crate::tutorial_flags::clear_position(&mut root, &original, key, false, now)
        {
            return Ok(Err(STALE));
        }
    }
    gear.sort_by_key(|r| r.0);
    root["equipment"] = json!(gear);
    let root = crate::period_inventory::write_remaining_inventory(&root, &bag, now)?;
    let mut actual = crate::period_inventory::effective_inventory(&root, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag || worn(&root, now)? != gear {
        return Ok(Err(STALE));
    }
    let mut cleared = row.clone();
    cleared.state_json = root.to_string();
    let Some(slot) = (9..=40 + crate::tutorial_flags::expansion(&root))
        .find(|s| !bag.iter().any(|r| r.0 == *s) && !crate::tutorial_flags::locked(&root, *s))
    else {
        return Ok(Err(FULL));
    };
    bag.push((slot, item, 1));
    let maximum = crate::repair_catalog::max_durability(item as u32)?;
    if maximum == 0 {
        return Err(invalid());
    }
    let Some(proposed) =
        crate::tutorial_flags::write_received_untimed(&cleared, root, &bag, now, |candidate| {
            (candidate == item).then_some(maximum)
        })?
    else {
        return Ok(Err(SAVE));
    };
    let mut next = proposed.state()?;
    let mut craft = NativeCraftView::read(&next)?.states;
    let end = reset(now)?;
    craft.insert(
        slot,
        CraftState {
            item,
            upgrade: 7,
            forge: 3,
            no_disassembly: true,
            no_epic_exchange: true,
            growth_until: end,
            ..Default::default()
        },
    );
    next["equipment_craft"] = serde_json::to_value(craft).map_err(|_| invalid())?;
    let mut actual = crate::period_inventory::effective_inventory(&next, now);
    actual.sort_unstable();
    bag.sort_unstable();
    if actual != bag || worn(&next, now)? != gear {
        return Ok(Err(SAVE));
    }
    let mut logical = proposed;
    logical.state_json = next.to_string();
    Ok(Ok(crate::quest_shared_cube::physical_after(
        physical,
        &logical,
        scope,
        &scope.globals,
        now,
    )?))
}
pub(crate) struct Scope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub expected: Option<&'a NativeAccountSnapshot>,
    pub current_owner: bool,
    pub phase: &'a str,
    pub grade: PcRewardGrade,
    pub now: i64,
}
pub(crate) struct Outcome {
    pub saved: Option<PreparedSessionCommand>,
    pub packets: Vec<EntryPacket>,
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    scope: Scope<'_>,
    body: &[u8],
) -> Result<Outcome, StoreError> {
    let player = scope.current_owner
        && scope.selected.is_some()
        && scope
            .expected
            .zip(scope.selected)
            .is_some_and(|(snapshot, row)| snapshot.account.id == row.account_id);
    let mut reason = ROOM;
    let mut saved = None;
    if player && scope.phase == "Town" {
        reason = GRADE;
        if scope.grade.has_reward() {
            reason = REQUEST;
            if let [1, 1, 0, choice] = body {
                let row = scope.selected.ok_or_else(invalid)?;
                let attempt = (|| {
                    let snapshot = store.account_snapshot(&row.account_id)?;
                    let physical = crate::quest_shared_cube::physical_selected(
                        scope.expected.ok_or_else(invalid)?,
                        &snapshot,
                        row,
                    )?;
                    match plan(&snapshot, &physical, scope.grade, *choice, scope.now)? {
                        Ok(next) => store
                            .save_native_character_no_cera_delta_stage(&snapshot, &next)
                            .map(Ok),
                        Err(reason) => Ok(Err(reason)),
                    }
                })();
                match attempt {
                    Ok(Ok(result)) => saved = Some(result),
                    Ok(Err(error)) => reason = error,
                    Err(
                        StoreError::Unavailable
                        | StoreError::RevisionConflict
                        | StoreError::InvalidRecord,
                    ) => reason = SAVE,
                    Err(error) => return Err(error),
                }
            }
        }
    }
    let mut packets = Vec::new();
    if player && scope.phase == "Town" {
        let (snapshot, row) = saved
            .as_ref()
            .map(|s| (&s.snapshot, &s.character))
            .or_else(|| scope.expected.zip(scope.selected))
            .ok_or_else(invalid)?;
        let (worn, _) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, scope.now)?;
        packets.push(packet(0, 13, worn));
        packets.push(packet(
            0,
            13,
            crate::inventory::main_bag_body(snapshot, row, scope.now)?,
        ));
    }
    packets.push(packet(
        1,
        485,
        if saved.is_some() {
            vec![1, 0]
        } else {
            vec![0, 1, 0]
        },
    ));
    if player {
        let text = if saved.is_some() {
            SUCCESS.to_owned()
        } else {
            format!("网吧武器 · {reason}")
        };
        for short in [false, true] {
            packets.push(packet(
                0,
                488,
                crate::town_entry::activity_body(&text, short)?,
            ))
        }
    }
    Ok(Outcome { saved, packets })
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    #[test]
    fn local_grade_and_reset() {
        assert_eq!(WEAPONS.iter().map(|r| r.len()).sum::<usize>(), 76);
        assert_eq!(weapon(15, 3), Some(416030049));
        assert_eq!(weapon(15, 4), None);
        assert_eq!(reset(86400 - 7201).unwrap(), 86400 - 7200);
        assert_eq!(reset(86400 - 7200).unwrap(), 2 * 86400 - 7200);
        let row = CharacterRecord {
            id: 1,
            account_id: "fixture".into(),
            slot: 0,
            name: "RentA".into(),
            level: 1,
            job: 0,
            state_json: json!({"inventory":[],"equipment":[]}).to_string(),
            favorite_slot: 0,
            other: Default::default(),
        };
        let snapshot = NativeAccountSnapshot {
            revision: 0,
            globals: json!({"AccountFixedMaterials":{"fixture":{"Version":1,"Revision":0,"Counts":[0,0,0,0,0,0,0,0,0,0,0,0]}}}),
            account: AccountRecord {
                id: "fixture".into(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![row.clone()],
        };
        for grade in [PcRewardGrade::None, PcRewardGrade::RoomOnly] {
            assert_eq!(plan(&snapshot, &row, grade, 0, 100).unwrap(), Err(GRADE));
        }
        for grade in [PcRewardGrade::Legendary, PcRewardGrade::Epic] {
            assert!(plan(&snapshot, &row, grade, 0, 100).unwrap().is_ok());
        }
    }
    #[test]
    #[ignore = "actual pinned C# source SQL fixture"]
    fn source_pc_weapon_parity() {
        use base64::{Engine, engine::general_purpose::STANDARD};
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_PC_WEAPON_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
        );
        let catalog = source["Catalog"].as_array().unwrap();
        assert_eq!(catalog.len(), 102);
        for entry in catalog {
            let item = weapon(
                entry["Job"].as_u64().unwrap() as u8,
                entry["Choice"].as_u64().unwrap() as u8,
            )
            .unwrap_or(0);
            assert_eq!(entry["Item"], item);
            if item > 0 {
                assert_eq!(
                    crate::repair_catalog::max_durability(item as u32).unwrap(),
                    entry["Durability"].as_u64().unwrap() as u16
                )
            }
        }
        let cases = source["Cases"].as_array().unwrap();
        assert_eq!(cases.len(), 13);
        let mut commits = 0;
        for case in cases {
            let before = &case["Before"];
            let after = &case["After"];
            let rows: Vec<CharacterRecord> =
                serde_json::from_value(before["Characters"].clone()).unwrap();
            let account: AccountRecord =
                serde_json::from_value(before["Accounts"][0].clone()).unwrap();
            let scope = NativeAccountSnapshot {
                revision: before["Revision"].as_i64().unwrap(),
                globals: before["Globals"].clone(),
                account,
                characters: rows.clone(),
            };
            let id = case["Role"].as_u64().unwrap() as u16;
            let row = rows.iter().find(|r| r.id == id).unwrap();
            let now = case["Now"].as_i64().unwrap();
            let expected = case["Saved"].as_bool().unwrap();
            let fault = case["Fault"].as_bool().unwrap();
            let planned = plan(
                &scope,
                row,
                PcRewardGrade::Epic,
                case["Choice"].as_u64().unwrap() as u8,
                now,
            )
            .unwrap();
            assert_eq!(
                planned.is_ok(),
                expected || fault,
                "{}: {planned:?}",
                case["Label"]
            );
            let projected_row = if expected {
                commits += 1;
                let proposed = planned.unwrap();
                let stored: Vec<CharacterRecord> =
                    serde_json::from_value(after["Characters"].clone()).unwrap();
                let actual = stored.iter().find(|r| r.id == id).unwrap();
                assert_eq!(
                    proposed.state().unwrap(),
                    actual.state().unwrap(),
                    "{}",
                    case["Label"]
                );
                assert!(
                    stored
                        .iter()
                        .filter(|r| r.id != id)
                        .all(|r| rows.contains(r))
                );
                assert_eq!(after["Revision"], scope.revision + 1);
                proposed
            } else {
                if !fault {
                    assert_eq!(
                        planned.unwrap_err(),
                        case["Reason"].as_str().unwrap(),
                        "{}",
                        case["Label"]
                    )
                }
                assert_eq!(before, after);
                row.clone()
            };
            let worn = crate::worn_inventory::ordinary_worn13_and_weapon14(&projected_row, now)
                .unwrap()
                .0;
            let bag = crate::inventory::main_bag_body(&scope, &projected_row, now).unwrap();
            assert_eq!(
                worn,
                STANDARD.decode(case["Worn"].as_str().unwrap()).unwrap(),
                "{} worn",
                case["Label"]
            );
            assert_eq!(
                bag,
                STANDARD.decode(case["Bag"].as_str().unwrap()).unwrap(),
                "{} bag",
                case["Label"]
            );
        }
        assert_eq!(commits, 6);
        println!("NATIVE_PC_WEAPON_SOURCE_PASS cases=13 commits=6 catalog=102");
    }
}
