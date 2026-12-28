//! Source 12-theme collection box layout, preserving each original grid order.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const GROUPS: [&[i32]; 12] = [
    &[
        10007322, 10007327, 10007332, 10007323, 10007328, 10007333, 10007324, 10007329, 10007334,
        10007325, 10007330, 10007335, 10007326, 10007331, 10007336,
    ],
    &[
        10007548, 10007549, 10007550, 10007551, 10007552, 10007553, 10007554, 10007555, 10007556,
        10007557, 10007558, 10007559,
    ],
    &[
        490000282, 490000289, 490000288, 490000281, 490000287, 490000286, 490000283, 490000285,
        490000284, 490000290, 490000280, -1,
    ],
    &[
        490003861, 490003862, 490003863, 490003864, 490003865, 490003866, 490003867, 490003868,
        490003869,
    ],
    &[
        490007148, 490007147, 490007146, 490007150, 490007149, 490007151, 490007144, 490007145,
        490007143,
    ],
    &[
        490703256, 490703264, 490703257, 490703261, 490703258, 490703263, 490703260, 490703262,
        490703259,
    ],
    &[
        490703779, 490703784, 490703780, 490703785, 490703781, 490703786, 490703782, 490703787,
        490703783, 490703788,
    ],
    &[
        490705309, 490705314, 490705310, 490705307, 490705306, 490705308, 490705312, 490705313,
        490705311,
    ],
    &[
        490705984, 490705985, 490705986, 490705987, 490705988, 0, 490705989, 490705990, 0,
        490705991, 490705992, 490705993,
    ],
    &[
        490708048, 490708049, 490708050, 490708047, 490708046, 0, 490708053, 490708054, 0,
        490708055, 490708057, 490708056,
    ],
    &[
        490709189, 490709193, 490709190, 490709191, 490709192, 0, 490709194, 490709195, 0,
        490709196, 490709198, 490709197,
    ],
    &[
        490710450, 490710448, 490710449, 490710451, 490710452, 0, 490710456, 490710457, 0,
        490710455, 490710453, 490710454,
    ],
];

const STATE_CHANGED: &str = "收集箱状态已变化，请重新打开。";
const WRONG_THEME: &str = "请重新打开收集箱并选择对应的主题。";
const TOWN: &str = "请回到城镇再操作收集箱。";
const NO_EXTENSION: &str = "收集箱已长期生效，不需要延期，未消耗物品。";
const WRONG_ITEM: &str = "请先选中对应收集箱，并使用该格指定的宝珠或卡片。";
const DUPLICATE: &str = "这一格已有该物品，没有重复放入。";
const LOCKED: &str = "原物品不在可用背包格，或已锁定，请核对后重试。";
const MISSING: &str = "收集箱中没有这件物品，请刷新后再取。";
const SAVE: &str = "本次未能保存，物品未移动，请稍后重试。";
const CARD_FULL: &str = "请在副职业栏留出可用位置，卡片仍在收集箱中。";
const BAG_FULL: &str = "请在消耗品栏留出可用位置，宝珠仍在收集箱中。";

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn valid_group(group: u8) -> bool {
    (1..=12).contains(&group)
}
fn group_for(item: i64) -> Option<u8> {
    let item = i32::try_from(item).ok().filter(|&item| item > 0)?;
    GROUPS
        .iter()
        .position(|group| group.contains(&item))
        .map(|index| index as u8 + 1)
}
fn shared(group: u8) -> bool {
    (10..=12).contains(&group)
}
fn cards(group: u8) -> bool {
    matches!(group, 3 | 7)
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
struct PersonalBoxes {
    selected: u8,
    items: Vec<i32>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct BoxView {
    selected: u8,
    items: BTreeSet<i32>,
}
/// Original selected-theme contribution, observed only from an existing validated box.
/// The client already derives these panel values from item IDs; do not apply
/// them again to base stats or use this observation as proof of eligibility.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExistingCollectBoxBonus {
    pub stats: i32,
    pub attack: i32,
    pub independent: i32,
    pub element: i32,
    pub resist: i32,
    pub fame: i32,
}

fn slot_effect(group: u8, index: usize) -> ExistingCollectBoxBonus {
    let effect = match group {
        1 if index.is_multiple_of(3) => 1,
        1 => 2,
        2..=6 => 3,
        7 if index.is_multiple_of(2) => 4,
        7 => 5,
        8 => 6,
        9 if index < 5 => 4,
        9 => 7,
        10 | 12 if index < 5 => 8,
        10 | 12 => 9,
        11 if index < 5 => 10,
        11 => 11,
        _ => 0,
    };
    use ExistingCollectBoxBonus as Bonus;
    match effect {
        1 => Bonus {
            stats: 6,
            ..Bonus::default()
        },
        2 => Bonus {
            stats: 12,
            ..Bonus::default()
        },
        3 => Bonus {
            attack: 8,
            independent: 12,
            ..Bonus::default()
        },
        4 => Bonus {
            stats: 10,
            ..Bonus::default()
        },
        5 => Bonus {
            element: 2,
            ..Bonus::default()
        },
        6 => Bonus {
            attack: 12,
            independent: 12,
            ..Bonus::default()
        },
        7 => Bonus {
            element: 2,
            resist: 2,
            ..Bonus::default()
        },
        8 => Bonus {
            attack: 10,
            independent: 10,
            fame: 15,
            ..Bonus::default()
        },
        9 => Bonus {
            stats: 10,
            element: 2,
            fame: 20,
            ..Bonus::default()
        },
        10 => Bonus {
            attack: 5,
            independent: 5,
            fame: 8,
            ..Bonus::default()
        },
        11 => Bonus {
            stats: 5,
            element: 1,
            fame: 10,
            ..Bonus::default()
        },
        _ => Bonus::default(),
    }
}

/// Read only the currently selected, already existing physical role's box.
/// Caller must establish current ownership; no state is materialized or modified.
pub fn observe_existing_collect_box_bonus(
    snapshot: &NativeAccountSnapshot,
    current_role: &CharacterRecord,
    current_owner: Option<bool>,
) -> Result<Option<ExistingCollectBoxBonus>, StoreError> {
    if current_owner != Some(true)
        || current_role.id == 0
        || current_role.account_id.is_empty()
        || current_role.account_id != snapshot.account.id
    {
        return Ok(None);
    }
    let mut rows = snapshot
        .characters
        .iter()
        .filter(|row| row.id == current_role.id);
    if rows.next() != Some(current_role) || rows.next().is_some() {
        return Ok(None);
    }
    Ok(BoxView::read(current_role, &snapshot.globals)?.map(|view| view.bonus()))
}

impl BoxView {
    fn bonus(&self) -> ExistingCollectBoxBonus {
        let mut total = ExistingCollectBoxBonus::default();
        for (index, &item) in GROUPS[usize::from(self.selected - 1)].iter().enumerate() {
            if item <= 0 || !self.items.contains(&item) {
                continue;
            }
            let add = slot_effect(self.selected, index);
            total.stats += add.stats;
            total.attack += add.attack;
            total.independent += add.independent;
            total.element += add.element;
            total.resist += add.resist;
            total.fame += add.fame;
        }
        total
    }
    pub(crate) fn read(row: &CharacterRecord, globals: &Value) -> Result<Option<Self>, StoreError> {
        let state = row.state()?;
        let personal = match state.get("collect_box") {
            None => PersonalBoxes {
                selected: 12,
                items: Vec::new(),
            },
            Some(data) => match serde_json::from_value::<PersonalBoxes>(data.clone()) {
                Ok(records) if valid_group(records.selected) => records,
                _ => return Ok(None),
            },
        };
        let mut items = BTreeSet::new();
        for item in personal.items {
            if group_for(i64::from(item)).is_none_or(shared) || !items.insert(item) {
                return Ok(None);
            }
        }
        if let Some(all) = globals.get("SharedCollectBoxes").filter(|v| !v.is_null()) {
            let Some(all) = all.as_object() else {
                return Ok(None);
            };
            if let Some(raw) = all.get(&row.account_id) {
                let Ok(account) = serde_json::from_value::<Vec<i32>>(raw.clone()) else {
                    return Ok(None);
                };
                for item in account {
                    if group_for(i64::from(item)).is_none_or(|group| !shared(group))
                        || !items.insert(item)
                    {
                        return Ok(None);
                    }
                }
            }
        }
        Ok(Some(Self {
            selected: personal.selected,
            items,
        }))
    }
    fn body(&self, group: u8) -> Vec<u8> {
        let items = GROUPS[usize::from(group - 1)]
            .iter()
            .filter(|item| self.items.contains(*item))
            .collect::<Vec<_>>();
        let mut body = vec![
            group,
            u8::from(group == self.selected),
            0,
            0,
            0,
            0,
            1,
            items.len() as u8,
        ];
        for &item in items {
            body.extend(item.to_le_bytes());
        }
        body
    }
    pub(crate) fn restore(&self) -> Vec<Vec<u8>> {
        (1..=12)
            .filter(|group| *group != self.selected)
            .chain(std::iter::once(self.selected))
            .map(|group| self.body(group))
            .collect()
    }
}
fn locked(state: &Value, slot: i32) -> bool {
    ["equipment_lock", "inventory_locks", "sort_lock"]
        .iter()
        .any(|key| {
            state.get(key).filter(|v| !v.is_null()).is_some_and(|v| {
                v.as_object()
                    .is_none_or(|map| map.contains_key(&slot.to_string()))
            })
        })
}
fn range(state: &Value, group: u8) -> std::ops::RangeInclusive<i32> {
    let stage = state
        .get("inventory_expansion_stage")
        .and_then(Value::as_i64)
        .and_then(|stage| i32::try_from(stage).ok())
        .unwrap_or(0)
        .clamp(0, 3);
    let first = if cards(group) { 233 } else { 65 };
    first..=first + 31 + 8 * stage
}
fn allowed_bag_position(state: &Value, group: u8, slot: i32) -> bool {
    range(state, group).contains(&slot) || !cards(group) && (3..=8).contains(&slot)
}
fn capacity(group: u8) -> i64 {
    if matches!(group, 1 | 2 | 4 | 5 | 6 | 8 | 9 | 10 | 12) {
        1000
    } else {
        i64::from(i32::MAX)
    }
}
#[derive(Clone, Copy)]
enum Operation {
    Select,
    Insert { slot: i32, item: i32 },
    Remove { item: i32 },
    Extend,
}
fn request(opcode: u16, body: &[u8]) -> Option<(u8, Operation)> {
    let group = *body.first()?;
    if !valid_group(group) {
        return None;
    }
    let operation = match opcode {
        1015 if body.len() == 1 => Operation::Select,
        1016 if body.len() == 8 && body[1] == 0 => Operation::Insert {
            slot: i32::from(u16::from_le_bytes(body[2..4].try_into().ok()?)),
            item: i32::from_le_bytes(body[4..8].try_into().ok()?),
        },
        1017 if body.len() == 5 => Operation::Remove {
            item: i32::from_le_bytes(body[1..5].try_into().ok()?),
        },
        1018 if body.len() == 8 && body[1] == 0 => Operation::Extend,
        _ => return None,
    };
    Some((group, operation))
}
struct Change {
    row: CharacterRecord,
    globals: Value,
    view: BoxView,
    attempted: bool,
}
fn stage(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    view: &BoxView,
    group: u8,
    operation: Operation,
    now: i64,
) -> Result<Result<Change, &'static str>, StoreError> {
    let mut contents = view.items.clone();
    let mut state = row.state()?;
    let old_state = state.clone();
    let mut next = row.clone();
    let mut globals = snapshot.globals.clone();
    match operation {
        Operation::Select if group == view.selected => {
            return Ok(Ok(Change {
                row: row.clone(),
                globals,
                view: view.clone(),
                attempted: false,
            }));
        }
        Operation::Select => {}
        Operation::Extend => return Ok(Err(NO_EXTENSION)),
        Operation::Insert { item, slot } => {
            if group != view.selected || group_for(i64::from(item)) != Some(group) {
                return Ok(Err(WRONG_ITEM));
            }
            if !contents.insert(item) {
                return Ok(Err(DUPLICATE));
            }
            if !allowed_bag_position(&state, group, slot) || locked(&state, slot) {
                return Ok(Err(LOCKED));
            }
            let mut bag = crate::tutorial_flags::inventory(&state, now);
            if bag.iter().filter(|entry| entry.0 == slot).count() != 1 {
                return Ok(Err(STATE_CHANGED));
            }
            let Some(at) = bag
                .iter()
                .position(|entry| entry.0 == slot && entry.1 == i64::from(item) && entry.2 > 0)
            else {
                return Ok(Err(STATE_CHANGED));
            };
            if bag[at].2 > 1 {
                bag[at].2 -= 1;
            } else {
                bag.remove(at);
                if !crate::tutorial_flags::clear_position(&mut state, &old_state, slot, false, now)
                {
                    return Ok(Err(STATE_CHANGED));
                }
            }
            let Some(updated) =
                crate::tutorial_flags::write_received_untimed(row, state, &bag, now, |_| None)?
            else {
                return Ok(Err(STATE_CHANGED));
            };
            next = updated;
        }
        Operation::Remove { item } => {
            if group != view.selected || group_for(i64::from(item)) != Some(group) {
                return Ok(Err(WRONG_ITEM));
            }
            if !contents.remove(&item) {
                return Ok(Err(MISSING));
            }
            let mut bag = crate::tutorial_flags::inventory(&state, now);
            let fail = if cards(group) { CARD_FULL } else { BAG_FULL };
            if let Some(at) = bag.iter().position(|entry| {
                entry.1 == i64::from(item)
                    && entry.2 >= 0
                    && entry.2 < capacity(group)
                    && !locked(&state, entry.0)
                    && allowed_bag_position(&state, group, entry.0)
            }) {
                bag[at].2 += 1;
            } else {
                let occupied = bag.iter().map(|entry| entry.0).collect::<BTreeSet<_>>();
                if occupied.len() != bag.len() {
                    return Ok(Err(fail));
                }
                let free = range(&state, group)
                    .chain((3..=8).filter(|_| !cards(group)))
                    .find(|slot| !occupied.contains(slot) && !locked(&state, *slot));
                let Some(slot) = free else {
                    return Ok(Err(fail));
                };
                bag.push((slot, i64::from(item), 1));
            }
            let Some(updated) = crate::tutorial_flags::write_received_untimed(
                row,
                state,
                &bag,
                now,
                |candidate| (candidate == i64::from(item)).then_some(0),
            )?
            else {
                return Ok(Err(fail));
            };
            next = updated;
        }
    }
    // Personal theme and groups 1–9 belong only to this role. The source
    // does not materialize the personal record when editing a shared theme.
    let mut state = next.state()?;
    if group != view.selected || !shared(group) {
        state["collect_box"] = serde_json::to_value(PersonalBoxes {
            selected: group,
            items: contents
                .iter()
                .copied()
                .filter(|&item| group_for(i64::from(item)).is_some_and(|group| !shared(group)))
                .collect(),
        })
        .map_err(|_| invalid())?;
    }
    if !matches!(operation, Operation::Select) && shared(group) {
        if globals.get("SharedCollectBoxes").is_none_or(Value::is_null) {
            // FileDb omits a null SharedCollectBoxes; its first materialized
            // value belongs after LatestAuctionChange, preserving every
            // unrelated field's relative order and SQL byte representation.
            let map = globals.as_object_mut().ok_or_else(invalid)?;
            let prior = std::mem::take(map);
            for (key, value) in prior {
                if key == "SharedCollectBoxes" {
                    continue;
                }
                let anchor = key == "LatestAuctionChange";
                map.insert(key, value);
                if anchor {
                    map.insert("SharedCollectBoxes".into(), json!({}));
                }
            }
            map.entry("SharedCollectBoxes").or_insert_with(|| json!({}));
        }
        let accounts = globals["SharedCollectBoxes"]
            .as_object_mut()
            .ok_or_else(invalid)?;
        let list = contents
            .iter()
            .copied()
            .filter(|&item| group_for(i64::from(item)).is_some_and(shared))
            .collect::<Vec<_>>();
        if list.is_empty() {
            accounts.shift_remove(&row.account_id);
        } else {
            accounts.insert(row.account_id.clone(), json!(list));
        }
    }
    next.state_json = state.to_string();
    let physical = crate::selection_switch::source_selected_physical(snapshot, &next)?;
    let before = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id)
        .ok_or_else(invalid)?;
    let projected = crate::selection_switch::commit_projection(snapshot, before, &physical, now)?;
    Ok(Ok(Change {
        row: projected,
        globals,
        view: BoxView {
            selected: group,
            items: contents,
        },
        attempted: true,
    }))
}

pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    group: u8,
    view: Option<BoxView>,
    reason: Option<&'static str>,
    current: bool,
}
impl Outcome {
    fn denied(reason: &'static str, view: Option<BoxView>, current: bool) -> Self {
        Self {
            prepared: None,
            group: 0,
            view,
            reason: Some(reason),
            current,
        }
    }
}
pub(crate) struct Context<'a> {
    pub(crate) current: bool,
    pub(crate) phase: &'a str,
    pub(crate) now: i64,
    pub(crate) fixed_revision: Option<i64>,
}
pub(crate) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: Context<'_>,
) -> Result<Outcome, StoreError> {
    let Some(selected) = selected.filter(|_| context.current) else {
        return Ok(Outcome::denied(WRONG_THEME, None, false));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let current = snapshot.characters.iter().find(|row| row.id == selected.id);
    let view = current
        .map(|row| BoxView::read(row, &snapshot.globals))
        .transpose()?
        .flatten();
    let restore = if context.phase == "Town" {
        view.clone()
    } else {
        None
    };
    let Some((group, operation)) = request(opcode, body) else {
        return Ok(Outcome::denied(WRONG_THEME, restore, true));
    };
    if context.phase != "Town" {
        return Ok(Outcome::denied(TOWN, None, true));
    }
    if matches!(operation, Operation::Extend) {
        return Ok(Outcome::denied(NO_EXTENSION, restore, true));
    }
    let denied = |reason| Ok(Outcome::denied(reason, restore.clone(), true));
    let (Some(current), Some(view)) = (current, view) else {
        return denied(STATE_CHANGED);
    };
    let runtime = if selected.state_json == current.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    let Ok(physical) = crate::selection_switch::source_selected_physical(&snapshot, &runtime)
    else {
        return denied(STATE_CHANGED);
    };
    if &physical != current
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != context.fixed_revision
    {
        return denied(STATE_CHANGED);
    }
    let change = match stage(&snapshot, &runtime, &view, group, operation, context.now)? {
        Ok(change) => change,
        Err(reason) => return denied(reason),
    };
    let prepared = if change.attempted {
        match store.save_native_collect_box_stage(&snapshot, &change.row, &change.globals) {
            Ok(result) => Some(result),
            Err(
                StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord,
            ) => return denied(SAVE),
            Err(error) => return Err(error),
        }
    } else {
        None
    };
    Ok(Outcome {
        prepared,
        group,
        view: Some(change.view),
        reason: None,
        current: true,
    })
}
pub(crate) fn publish(
    outcome: Outcome,
    opcode: u16,
    now: i64,
    mut send: impl FnMut(u8, u16, &[u8]) -> Result<(), StoreError>,
) -> Result<(), StoreError> {
    if let Some(reason) = outcome.reason {
        send(1, opcode, &[0, if opcode == 1017 { 21 } else { 95 }, 0])?;
        if outcome.current {
            if let Some(view) = outcome.view {
                send(0, 1018, &view.body(view.selected))?;
            }
            for short in [false, true] {
                send(0, 488, &crate::town_entry::activity_body(reason, short)?)?;
            }
        }
        return Ok(());
    }
    let group = outcome.group;
    let ack = if opcode == 1015 {
        vec![1, group]
    } else {
        vec![1]
    };
    send(1, opcode, &ack)?;
    if opcode != 1015 {
        let prepared = outcome.prepared.as_ref().ok_or_else(invalid)?;
        let mut body =
            crate::inventory::main_bag_body(&prepared.snapshot, &prepared.character, now)?;
        crate::craft::NativeCraftView::read(&prepared.character.state()?)?
            .project_packet(0, 13, &mut body)?;
        send(0, 13, &body)?;
    }
    send(0, 1018, &outcome.view.ok_or_else(invalid)?.body(group))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn row(state: Value) -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "owner".into(),
            slot: 0,
            name: "fixture".into(),
            level: 14,
            job: 0,
            state_json: state.to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }

    #[test]
    fn catalog_and_read_only_projection() {
        let catalog = GROUPS
            .iter()
            .flat_map(|group| group.iter().copied().filter(|&item| item > 0))
            .collect::<Vec<_>>();
        assert_eq!(catalog.len(), 124);
        assert_eq!(catalog.iter().collect::<BTreeSet<_>>().len(), 124);
        let role = row(json!({"collect_box":{"Selected":1,"Items":[10007327,10007322]}}));
        let globals = json!({"SharedCollectBoxes":{"owner":[490708048]}});
        let view = BoxView::read(&role, &globals).unwrap().unwrap();
        let frames = view.restore();
        assert_eq!(frames.len(), 12);
        assert_eq!(frames.last().unwrap()[..8], [1, 1, 0, 0, 0, 0, 1, 2]);
        assert_eq!(&frames.last().unwrap()[8..12], &10007322i32.to_le_bytes());
        assert_eq!(&frames.last().unwrap()[12..16], &10007327i32.to_le_bytes());
        assert!(frames.iter().any(|frame| frame[0] == 10 && frame[7] == 1));
        assert!(
            BoxView::read(
                &row(json!({"collect_box":{"Selected":1,"Items":[10007322,10007322]}})),
                &globals
            )
            .unwrap()
            .is_none()
        );
        assert!(
            BoxView::read(&role, &json!({"SharedCollectBoxes":{"owner":[10007322]}}))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn malformed_operations_do_not_plan() {
        assert!(request(1015, &[0]).is_none());
        assert!(request(1015, &[13]).is_none());
        assert!(request(1016, &[1, 0]).is_none());
        assert!(request(1018, &[1, 1, 0, 0, 0, 0, 0, 0]).is_none());
        assert!(matches!(
            request(1015, &[12]),
            Some((12, Operation::Select))
        ));
        assert!(matches!(
            request(1018, &[1, 0, 0, 0, 0, 0, 0, 0]),
            Some((1, Operation::Extend))
        ));
    }

    fn snapshot(role: &CharacterRecord, globals: Value) -> NativeAccountSnapshot {
        NativeAccountSnapshot {
            revision: 1,
            globals,
            account: crate::store::AccountRecord {
                id: role.account_id.clone(),
                created: 0,
                password_hash: None,
                other: Default::default(),
            },
            characters: vec![role.clone()],
        }
    }

    #[test]
    fn full_bag_preserves_box_item() {
        let bag = (65..=96)
            .chain(3..=8)
            .map(|slot| [slot, 10007327, 1])
            .collect::<Vec<_>>();
        let role = row(json!({"collect_box":{"Selected":1,"Items":[10007322]},"inventory":bag}));
        let snapshot = snapshot(&role, json!({}));
        let view = BoxView::read(&role, &snapshot.globals).unwrap().unwrap();
        let result = stage(
            &snapshot,
            &role,
            &view,
            1,
            Operation::Remove { item: 10007322 },
            0,
        )
        .unwrap();
        assert!(matches!(result, Err(BAG_FULL)));
        assert!(view.items.contains(&10007322));
        assert_eq!(role, snapshot.characters[0]);
    }

    #[test]
    fn shared_insert_moves_one_copy_and_keeps_personal_selection() {
        let role = row(
            json!({"collect_box":{"Selected":10,"Items":[10007322]},"inventory":[[65,490708048,2]]}),
        );
        let snapshot = snapshot(&role, json!({"SharedCollectBoxes":{"sibling":[490710448]}}));
        let view = BoxView::read(&role, &snapshot.globals).unwrap().unwrap();
        let Ok(change) = stage(
            &snapshot,
            &role,
            &view,
            10,
            Operation::Insert {
                slot: 65,
                item: 490708048,
            },
            0,
        )
        .unwrap() else {
            panic!("valid shared insert");
        };
        assert_eq!(
            change.row.state().unwrap()["inventory"],
            json!([[65, 490708048, 1]])
        );
        assert_eq!(
            change.row.state().unwrap()["collect_box"],
            role.state().unwrap()["collect_box"]
        );
        assert_eq!(
            change.globals["SharedCollectBoxes"]["owner"],
            json!([490708048])
        );
        assert_eq!(
            change.globals["SharedCollectBoxes"]["sibling"],
            json!([490710448])
        );
        assert!(change.view.items.contains(&10007322));
        assert!(change.view.items.contains(&490708048));
    }

    #[test]
    fn first_shared_insert_uses_source_field_position() {
        let role =
            row(json!({"collect_box":{"Selected":10,"Items":[]},"inventory":[[65,490708048,1]]}));
        let snapshot = snapshot(
            &role,
            json!({"NextCharId":2,"LatestAuctionChange":"fixture","BattlePass":{}}),
        );
        let view = BoxView::read(&role, &snapshot.globals).unwrap().unwrap();
        let Ok(change) = stage(
            &snapshot,
            &role,
            &view,
            10,
            Operation::Insert {
                slot: 65,
                item: 490708048,
            },
            0,
        )
        .unwrap() else {
            panic!("valid shared insert");
        };
        let fields = change
            .globals
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>();
        assert_eq!(
            fields,
            [
                "NextCharId",
                "LatestAuctionChange",
                "SharedCollectBoxes",
                "BattlePass"
            ]
        );
    }

    #[test]
    fn original_collect_box_benefits_every_existing_subset() {
        // Fixed source-only BoxView.Current proof, with detached existing
        // sets. No character status, ownership, or collection grant is made.
        fn add(digest: &mut u64, value: i32) {
            for byte in value.to_le_bytes() {
                *digest = (*digest ^ u64::from(byte)).wrapping_mul(1_099_511_628_211);
            }
        }
        let all: BTreeSet<_> = GROUPS
            .iter()
            .flat_map(|group| group.iter().copied())
            .filter(|&item| item > 0)
            .collect();
        assert_eq!(all.len(), 124);
        let mut digest = 14_695_981_039_346_656_037u64;
        let mut cases = 0;
        for (index, group) in GROUPS.iter().enumerate() {
            let selected = (index + 1) as u8;
            let items: Vec<_> = group.iter().copied().filter(|&item| item > 0).collect();
            assert!((1..=15).contains(&items.len()));
            assert!(
                items
                    .iter()
                    .all(|&item| group_for(i64::from(item)) == Some(selected))
            );
            let outside: BTreeSet<_> = all
                .iter()
                .copied()
                .filter(|item| !items.contains(item))
                .collect();
            for mask in 0..(1usize << items.len()) {
                let owned: BTreeSet<_> = items
                    .iter()
                    .enumerate()
                    .filter(|(offset, _)| mask & (1usize << *offset) != 0)
                    .map(|(_, &item)| item)
                    .collect();
                let view = BoxView {
                    selected,
                    items: owned.clone(),
                };
                let original = view.clone();
                let result = view.bonus();
                let expected_order = items
                    .iter()
                    .filter(|item| owned.contains(item))
                    .flat_map(|item| item.to_le_bytes())
                    .collect::<Vec<_>>();
                let observed = view.body(selected);
                assert_eq!(&observed[8..], expected_order);
                assert_eq!(view, original);

                let mixed = BoxView {
                    selected,
                    items: owned.union(&outside).copied().collect(),
                };
                let original_mixed = mixed.clone();
                assert_eq!(mixed.bonus(), result);
                assert_eq!(mixed.body(selected), observed);
                assert_eq!(mixed, original_mixed);
                for value in [
                    i32::from(selected),
                    mask as i32,
                    result.stats,
                    result.attack,
                    result.independent,
                    result.element,
                    result.resist,
                    result.fame,
                ] {
                    add(&mut digest, value);
                }
                cases += 1;
            }
        }
        assert_eq!(cases, 46_080);
        assert_eq!(format!("{digest:016x}"), "c1e5ab30a3a94f45");
    }

    #[test]
    fn original_selected_theme_bonus_all_twelve_layouts() {
        // Source CollectBoxCN.Pvf.cs Benefits: test-only existing holdings,
        // not acquisition, new eligibility, or an applied stat contribution.
        let expected = [
            [150, 0, 0, 0, 0, 0],
            [0, 96, 144, 0, 0, 0],
            [0, 88, 132, 0, 0, 0],
            [0, 72, 108, 0, 0, 0],
            [0, 72, 108, 0, 0, 0],
            [0, 72, 108, 0, 0, 0],
            [50, 0, 0, 10, 0, 0],
            [0, 108, 108, 0, 0, 0],
            [50, 0, 0, 10, 10, 0],
            [50, 50, 50, 10, 0, 175],
            [25, 25, 25, 5, 0, 90],
            [50, 50, 50, 10, 0, 175],
        ];
        let personal = GROUPS[..9]
            .iter()
            .flat_map(|slots| slots.iter().copied())
            .filter(|item| *item > 0)
            .collect::<Vec<_>>();
        let account = GROUPS[9..]
            .iter()
            .flat_map(|slots| slots.iter().copied())
            .filter(|item| *item > 0)
            .collect::<Vec<_>>();
        for (index, want) in expected.into_iter().enumerate() {
            let role = row(json!({"collect_box":{"Selected":index + 1,"Items":personal}}));
            let snapshot = snapshot(&role, json!({"SharedCollectBoxes":{"owner":account}}));
            let old_globals = snapshot.globals.clone();
            let bonus = observe_existing_collect_box_bonus(&snapshot, &role, Some(true))
                .unwrap()
                .unwrap();
            assert_eq!(
                [
                    bonus.stats,
                    bonus.attack,
                    bonus.independent,
                    bonus.element,
                    bonus.resist,
                    bonus.fame
                ],
                want
            );
            assert_eq!(snapshot.characters[0], role);
            assert_eq!(snapshot.globals, old_globals);
        }
    }

    #[test]
    fn existing_bonus_separates_role_selection_shared_owner_and_invalid_records() {
        let a = row(json!({"collect_box":{"Selected":1,"Items":[10007322,10007327]}}));
        let mut b = row(json!({"collect_box":{"Selected":10,"Items":[]}}));
        b.id = 2;
        b.slot = 1;
        let mut snapshot = snapshot(
            &a,
            json!({"SharedCollectBoxes":{"owner":[490708048,490708053],"other":[490708049]}}),
        );
        snapshot.characters.push(b.clone());
        let observe =
            |role, owner| observe_existing_collect_box_bonus(&snapshot, role, owner).unwrap();
        assert_eq!(
            observe(&a, Some(true)),
            Some(ExistingCollectBoxBonus {
                stats: 18,
                ..Default::default()
            })
        );
        assert_eq!(
            observe(&b, Some(true)),
            Some(ExistingCollectBoxBonus {
                stats: 10,
                attack: 10,
                independent: 10,
                element: 2,
                fame: 35,
                ..Default::default()
            })
        );
        assert_eq!(observe(&b, None), None);
        assert_eq!(observe(&b, Some(false)), None);
        let mut foreign = b.clone();
        foreign.account_id = "other".into();
        assert_eq!(observe(&foreign, Some(true)), None);
        let stale = row(json!({}));
        assert_eq!(observe(&stale, Some(true)), None);
        snapshot.characters.push(b.clone());
        assert_eq!(
            observe_existing_collect_box_bonus(&snapshot, &b, Some(true)).unwrap(),
            None
        );
        snapshot.characters.pop();
        snapshot.globals = json!({"SharedCollectBoxes":{"owner":[490708048,490708048]}});
        assert_eq!(
            observe_existing_collect_box_bonus(&snapshot, &b, Some(true)).unwrap(),
            None
        );
        snapshot.globals = json!({});
        let default_role = row(json!({}));
        snapshot.characters[0] = default_role.clone();
        assert_eq!(
            observe_existing_collect_box_bonus(&snapshot, &default_role, Some(true)).unwrap(),
            Some(ExistingCollectBoxBonus::default())
        );
        let malformed = row(json!({"collect_box":{"Selected":1,"Items":[490708048]}}));
        snapshot.characters[0] = malformed.clone();
        assert_eq!(
            observe_existing_collect_box_bonus(&snapshot, &malformed, Some(true)).unwrap(),
            None
        );
    }
}
