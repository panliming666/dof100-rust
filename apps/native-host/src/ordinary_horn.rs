//! Exact fd72 #529 ordinary paid server horn kind62 only. The current native
//! local server owns all store mutations; actual publication is separate and
//! generation-bound. No other horn, item link, cross-channel route or reward.
use crate::{
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::{
    native_encoded_name::{VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile},
    native_shared_materials::SharedMaterialKind,
};
use serde_json::{Value, json};
pub(crate) const HORN: i64 = 490709218;
const PRODUCT: u32 = 105955;
const COST: i64 = 130;
const TITLE: u32 = 6598;
const MAX_COUNT: i64 = 100;
const LEVEL: u8 = 50;
pub(crate) const KIND: u8 = 62;
pub(crate) const WRONG_PHASE: &str = "请回到城镇后使用服务器喇叭";
pub(crate) const LINK_DENIED: &str = "暂时无法核对物品链接，请去掉链接后再发";
pub(crate) const BAD_TEXT: &str = "请检查喊话内容和长度";
pub(crate) const BLANK: &str = "请输入喊话文字";
pub(crate) const BAD_PACKET: &str = "喊话内容不完整，请重新输入";
pub(crate) const DUPLICATE: &str = "相同的喊话刚刚已经发出";
const BAD_OWNER: &str = "请确认角色已达50级并重新选择喇叭";
const BAD_STANDING: &str = "全民公敌无法使用喇叭";
const BAD_SLOT: &str = "请检查喇叭的位置、数量和道具锁";
const SAVE_FAILED: &str = "这次喊话未保存，请稍后再试";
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
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}
pub(crate) fn feedback(reason: &str) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = Vec::new();
    crate::ordinary3_entry::feedback(&mut packets, &format!("{reason}，未扣喇叭。"))?;
    Ok(packets)
}
fn cera(row: &CharacterRecord) -> Option<i64> {
    row.state()
        .ok()?
        .get("cera")?
        .as_i64()
        .filter(|n| (0..=i64::from(i32::MAX)).contains(n))
}
fn canonical_bag(state: &Value, now: i64) -> Option<Vec<(i32, i64, i64)>> {
    if state
        .get("inventory_expansion_stage")
        .is_some_and(|v| !v.is_null() && v.as_i64() != Some(0))
    {
        return None;
    }
    let mut rows = Vec::new();
    let mut last = 0;
    for raw in state.get("inventory")?.as_array()? {
        let r = raw.as_array().filter(|a| a.len() == 3)?;
        let slot = i32::try_from(r[0].as_i64()?).ok()?;
        let item = r[1]
            .as_i64()
            .filter(|v| *v > 0 && *v < i64::from(u32::MAX))?;
        let count = r[2]
            .as_i64()
            .filter(|v| (1..=i64::from(i32::MAX)).contains(v))?;
        if !(slot == 1 && item == 1 || matches!(slot,3..=8|9..=40|65..=96|121..=152|177..=208))
            || slot <= last
            || SharedMaterialKind::ALL
                .iter()
                .any(|kind| i64::from(kind.item()) == item)
        {
            return None;
        }
        last = slot;
        rows.push((slot, item, count));
    }
    (crate::period_inventory::effective_inventory(state, now) == rows
        && crate::inventory::rows_at(state, now).is_ok_and(|r| r == rows))
    .then_some(rows)
}
fn position_clean(state: &Value, slot: i32) -> bool {
    if crate::tutorial_flags::locked(state, slot)
        || !crate::main_bag_moves::gear_positions_known(state, &[slot])
    {
        return false;
    }
    for key in [
        "equipment_lock",
        "inventory_locks",
        "sort_lock",
        "unsealed",
        "durability",
        "equipment_craft",
        "change_ability",
        "adventure_item_expiry",
    ] {
        let Some(v) = state.get(key).filter(|v| !v.is_null()) else {
            continue;
        };
        let Some(map) = v.as_object() else {
            return false;
        };
        if map.keys().any(|s| {
            s.parse::<i32>().ok().is_none_or(|n| {
                n < 0 || s != &n.to_string() || (363..=374).contains(&n) || n == slot
            })
        }) {
            return false;
        }
    }
    true
}
fn physical_scope(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
) -> Result<bool, StoreError> {
    if row.level != LEVEL
        || row.job != 0
        || row.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|v| v == row)
        || crate::legacy_fixed::blocked(&snapshot.globals, &row.account_id)
        || row.state()?["grow_type"].as_i64() != Some(0)
    {
        return Ok(false);
    }
    let pool = &snapshot.globals["AccountFixedMaterials"][&row.account_id];
    Ok(cera(row).is_some()
        && snapshot.globals["AccountCera"][&row.account_id].as_i64() == cera(row)
        && pool["Version"].as_i64() == Some(1)
        && pool["Revision"].as_i64().is_some_and(|v| v >= 0)
        && pool["Counts"]
            .as_array()
            .is_some_and(|a| a.len() == 12 && a.iter().all(|v| v.as_i64() == Some(0))))
}
fn same_cached(
    snapshot: &NativeAccountSnapshot,
    selected: &CharacterRecord,
    requested: Option<&RequestedRoster>,
) -> Result<bool, StoreError> {
    Ok(
        crate::ordinary3_card_session::selected_matches_current(snapshot, selected)?
            && requested.is_some_and(|old| {
                old.row.id == selected.id
                    && old.row.account_id == selected.account_id
                    && old.row.state_json == selected.state_json
                    && fixed_view_revision(snapshot, &selected.account_id).ok()
                        == Some(old.fixed_revision)
            }),
    )
}
pub(crate) fn purchase(body: &[u8]) -> bool {
    body.len() == 19
        && body[..7] == [0, 0, 1, 0, 0, 0, 0]
        && u32::from_le_bytes(body[7..11].try_into().expect("length")) == PRODUCT
        && body[11..].iter().all(|v| *v == 0)
}
fn wallet(amount: i64) -> EntryPacket {
    let mut b = vec![1];
    b.extend((amount as u32).to_le_bytes());
    b.extend([0; 8]);
    packet(0, 53, b)
}
pub(crate) struct Paid {
    pub(crate) saved: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
}
fn paid_denied(code: u8, amount: i64) -> Paid {
    let mut b = vec![0, code, 0, 0];
    b.extend(u32::MAX.to_le_bytes());
    b.extend(PRODUCT.to_le_bytes());
    b.extend([0; 12]);
    Paid {
        saved: None,
        packets: vec![packet(1, 64, b), wallet(amount)],
    }
}
fn paid_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    now: i64,
) -> Result<Option<(CharacterRecord, Vec<EntryPacket>)>, StoreError> {
    if !physical_scope(snapshot, row)? {
        return Ok(None);
    };
    let amount = cera(row).ok_or_else(invalid)?;
    if amount < COST || now < 0 {
        return Ok(None);
    }
    let mut state = row.state()?;
    let Some(mut rows) = canonical_bag(&state, now) else {
        return Ok(None);
    };
    if rows.iter().any(|v| v.1 == HORN)
        || crate::period_inventory::voucher_days(HORN) != 0
        || crate::repair_catalog::max_durability(HORN as u32)? != 0
    {
        return Ok(None);
    }
    let Some(slot) = (3..=8).chain(65..=96).find(|slot| {
        !rows.iter().any(|r| r.0 == *slot) && !crate::tutorial_flags::locked(&state, *slot)
    }) else {
        return Ok(None);
    };
    if !position_clean(&state, slot) {
        return Ok(None);
    }
    rows.push((slot, HORN, 1));
    rows.sort_unstable();
    state["inventory"] = serde_json::to_value(&rows).map_err(|_| invalid())?;
    state["cera"] = json!(amount - COST);
    let mut next = row.clone();
    next.state_json = state.to_string();
    if commit_projection(snapshot, row, &next, now)? != next {
        return Ok(None);
    }
    let mut ack = vec![1, 0];
    ack.extend(u32::MAX.to_le_bytes());
    ack.extend(PRODUCT.to_le_bytes());
    ack.extend([0; 14]);
    let new = crate::ordinary3_pickup::item_update(&state, slot, HORN, 1, 0)?;
    Ok(Some((
        next,
        vec![
            packet(1, 64, ack),
            packet(0, 916, new),
            wallet(amount - COST),
        ],
    )))
}
pub(crate) fn buy(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    requested: Option<&RequestedRoster>,
    current: bool,
    legal: bool,
    now: i64,
) -> Result<Paid, StoreError> {
    let Some(selected) = selected.filter(|_| current && legal) else {
        return Ok(paid_denied(20, 0));
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    if !same_cached(&snapshot, selected, requested)? {
        return Ok(paid_denied(20, 0));
    };
    let physical = source_selected_physical(&snapshot, selected)?;
    if !physical_scope(&snapshot, &physical)? || cera(selected) != cera(&physical) {
        return Ok(paid_denied(20, 0));
    };
    let amount = cera(&physical).ok_or_else(invalid)?;
    if amount < COST {
        return Ok(paid_denied(11, amount));
    };
    let (candidate, packets) = match paid_plan(&snapshot, &physical, now) {
        Ok(Some(v)) => v,
        Ok(None) | Err(StoreError::InvalidRecord) => return Ok(paid_denied(20, amount)),
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_cera_debit_stage(&snapshot, &candidate, COST) {
        Ok(s) => s,
        Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
        Err(_) => return Ok(paid_denied(20, amount)),
    };
    Ok(Paid {
        saved: Some(saved),
        packets,
    })
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Speech {
    pub(crate) slot: i32,
    pub(crate) text: String,
}
pub(crate) fn speech(body: &[u8]) -> Result<Result<Speech, &'static str>, StoreError> {
    if body.len() < 11 || body[0] != KIND || body[1..3] != [0, 0] {
        return Ok(Err(BAD_TEXT));
    }
    let size = i32::from_le_bytes(body[7..11].try_into().expect("length"));
    if !(0..=511).contains(&size) {
        return Ok(Err(BAD_TEXT));
    };
    let end = 11 + size as usize;
    let Some(bytes) = body.get(11..end) else {
        return Ok(Err(BAD_TEXT));
    };
    let Ok(text) = codec()?.decode_optional_text(bytes, 511) else {
        return Ok(Err(BAD_TEXT));
    };
    if text.chars().any(char::is_control) || text.encode_utf16().count() >= 255 {
        return Ok(Err(BAD_TEXT));
    };
    let text = text.replace('%', " ");
    if text.trim().is_empty() {
        return Ok(Err(BLANK));
    };
    if end != body.len() {
        return Ok(Err(BAD_PACKET));
    };
    Ok(Ok(Speech {
        slot: i32::from_le_bytes(body[3..7].try_into().expect("length")),
        text,
    }))
}
fn text(out: &mut Vec<u8>, msg: &str, max: usize) -> Result<bool, StoreError> {
    if msg.chars().any(char::is_control) {
        return Ok(false);
    };
    let Ok(bytes) = codec()?.encode_text(msg) else {
        return Ok(false);
    };
    if bytes.len() > max {
        return Ok(false);
    };
    out.extend((bytes.len() as u32).to_le_bytes());
    out.extend(bytes);
    Ok(true)
}
fn echo(
    row: &CharacterRecord,
    request: &Speech,
    group: u8,
    channel: u8,
) -> Result<Option<Vec<u8>>, StoreError> {
    let mut b = vec![KIND, group, 0, channel];
    b.extend(row.id.to_le_bytes());
    if !text(&mut b, &row.name, 29)? || !text(&mut b, &request.text, 511)? || !text(&mut b, "", 16)?
    {
        return Ok(None);
    };
    Ok(Some(b))
}
struct SpentPlan {
    row: CharacterRecord,
    echo: Vec<u8>,
    delta: Vec<u8>,
}
fn spend_plan(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    request: &Speech,
    group: u8,
    channel: u8,
    now: i64,
) -> Result<Result<SpentPlan, &'static str>, StoreError> {
    if !physical_scope(snapshot, row)? {
        return Ok(Err(BAD_OWNER));
    }
    if crate::social_state::standing(&snapshot.globals, &row.account_id, i32::from(row.id))? >= 300
    {
        return Ok(Err(BAD_STANDING));
    };
    let Some(echo) = echo(row, request, group, channel)? else {
        return Ok(Err(BAD_PACKET));
    };
    let mut state = row.state()?;
    let Some(mut rows) = canonical_bag(&state, now) else {
        return Ok(Err(BAD_SLOT));
    };
    let slot = request.slot;
    if !((3..=8).contains(&slot) || (65..=96).contains(&slot))
        || !position_clean(&state, slot)
        || rows.iter().filter(|r| r.1 == HORN).count() != 1
    {
        return Ok(Err(BAD_SLOT));
    }
    let Some(at) = rows.iter().position(|r| *r == (slot, HORN, 1)) else {
        return Ok(Err(BAD_SLOT));
    };
    // Exact tested owner has no active title6598; additional title notification
    // variants are outside this ordinary single-horn slice.
    if crate::quests::ids(&state, "accepted_quests")?.contains(&TITLE)
        || crate::quests::ids(&state, "completed_quests")?.contains(&TITLE)
    {
        return Ok(Err(BAD_OWNER));
    }
    let mut actions = match state.get("title_actions") {
        None | Some(Value::Null) => json!({}),
        Some(v) if v.is_object() => v.clone(),
        _ => return Ok(Err(BAD_SLOT)),
    };
    if actions.as_object().is_none_or(|m| {
        m.keys().any(|key| {
            key.parse::<u32>()
                .ok()
                .is_none_or(|n| n == 0 || key != &n.to_string())
        })
    }) {
        return Ok(Err(BAD_SLOT));
    }
    let key = TITLE.to_string();
    let prior = match actions.get(&key) {
        None | Some(Value::Null) => 0,
        Some(v) => match v.as_i64().and_then(|n| i32::try_from(n).ok()) {
            Some(n) => i64::from(n.max(0)),
            None => return Ok(Err(BAD_SLOT)),
        },
    };
    if prior < MAX_COUNT {
        actions[&key] = json!(prior + 1);
        state["title_actions"] = actions;
    }
    rows.remove(at);
    state["inventory"] = serde_json::to_value(&rows).map_err(|_| invalid())?;
    let mut next = row.clone();
    next.state_json = state.to_string();
    if commit_projection(snapshot, row, &next, now)? != next {
        return Ok(Err(BAD_SLOT));
    }
    let delta = crate::ordinary3_pickup::item_update(&state, slot, i64::from(u32::MAX), 0, 0)?;
    Ok(Ok(SpentPlan {
        row: next,
        echo,
        delta,
    }))
}
pub(crate) struct Spent {
    pub(crate) saved: PreparedSessionCommand,
    pub(crate) echo: Vec<u8>,
    pub(crate) delta: Vec<u8>,
}
pub(crate) fn spend(
    store: &NativeMysqlStore,
    selected: &CharacterRecord,
    requested: Option<&RequestedRoster>,
    request: &Speech,
    group: u8,
    channel: u8,
    now: i64,
) -> Result<Result<Spent, &'static str>, StoreError> {
    let snapshot = store.account_snapshot(&selected.account_id)?;
    if !same_cached(&snapshot, selected, requested)? {
        return Ok(Err(BAD_OWNER));
    };
    let physical = source_selected_physical(&snapshot, selected)?;
    let p = match spend_plan(&snapshot, &physical, request, group, channel, now) {
        Ok(Ok(v)) => v,
        Ok(Err(e)) => return Ok(Err(e)),
        Err(StoreError::InvalidRecord) => return Ok(Err(BAD_SLOT)),
        Err(e) => return Err(e),
    };
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &p.row) {
        Ok(s) => s,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Err(SAVE_FAILED));
        }
        Err(e) => return Err(e),
    };
    Ok(Ok(Spent {
        saved,
        echo: p.echo,
        delta: p.delta,
    }))
}
pub(crate) fn wrong_use(
    selected: &CharacterRecord,
    body: &[u8],
    now: i64,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    if body.len() != 10
        || u32::from_le_bytes(body[6..10].try_into().expect("length")) != HORN as u32
    {
        return Ok(None);
    };
    let slot = i32::from(u16::from_le_bytes([body[0], body[1]]));
    let state = selected.state()?;
    if !canonical_bag(&state, now).is_some_and(|rows| rows.iter().any(|r| *r == (slot, HORN, 1))) {
        return Ok(None);
    };
    let mut packets = vec![packet(1, 44, crate::pet_rename::item_use_rejection(body))];
    crate::ordinary3_entry::feedback(&mut packets, "请在城镇打开喊话框发送消息，未扣喇叭。")?;
    Ok(Some(packets))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::AccountRecord;
    use base64::{Engine, engine::general_purpose::STANDARD};
    fn actual_row(snapshot: &Value, owner: &str) -> CharacterRecord {
        snapshot["Characters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| serde_json::from_str::<CharacterRecord>(v.as_str().unwrap()).unwrap())
            .find(|v| v.account_id == owner)
            .unwrap()
    }
    #[test]
    #[ignore = "actual fixed source #529 paid owner and held horn snapshots; detached guards only"]
    fn ordinary_horn_source_guards() {
        let source: Value = serde_json::from_slice(
            &std::fs::read(std::env::var("CSHARP_ORDINARY_HORN_JSON").unwrap()).unwrap(),
        )
        .unwrap();
        assert_eq!(
            source["SourceCommit"],
            "fd72e69992bcdf9cf46257469944832420df8a28"
        );
        assert_eq!(source["RustCommit"], std::env::var("RUST_COMMIT").unwrap());
        assert_eq!(source["Complete"], true);
        assert_eq!(source["LocalSyntheticPeersOnly"], true);
        let owner = std::env::var("CN100_HORN_SENDER_OWNER").unwrap();
        assert_eq!(source["Owners"]["SENDER"], owner);
        let cases = source["Cases"].as_array().unwrap();
        let case = |label: &str| cases.iter().find(|s| s["Label"] == label).unwrap();
        let buy_case = case("paid-horn");
        let before = &buy_case["Before"];
        let row = actual_row(before, &owner);
        let account: AccountRecord = before["Accounts"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| serde_json::from_str::<AccountRecord>(v.as_str().unwrap()).unwrap())
            .find(|v| v.id == owner)
            .unwrap();
        let globals: Value = serde_json::from_str(before["Globals"].as_str().unwrap()).unwrap();
        let snap = |r: &CharacterRecord, g: &Value| NativeAccountSnapshot {
            revision: before["Revision"].as_i64().unwrap(),
            globals: g.clone(),
            account: account.clone(),
            characters: vec![r.clone()],
        };
        let now = row.state().unwrap()["created"].as_i64().unwrap();
        let body = STANDARD.decode(buy_case["Body"].as_str().unwrap()).unwrap();
        assert!(purchase(&body));
        let (candidate, packets) = paid_plan(&snap(&row, &globals), &row, now)
            .unwrap()
            .unwrap();
        assert_eq!(
            candidate.state().unwrap(),
            actual_row(&buy_case["After"], &owner).state().unwrap()
        );
        assert_eq!(
            packets
                .iter()
                .map(|p| (p.class, p.opcode))
                .collect::<Vec<_>>(),
            vec![(1, 64), (0, 916), (0, 53)]
        );
        let speech_case = case("local-speech-and-duplicate");
        let held = actual_row(&speech_case["Before"], &owner);
        let actual = held.state().unwrap();
        let wrong = case("wrong-action");
        let wrong_body = STANDARD.decode(wrong["Body"].as_str().unwrap()).unwrap();
        let source_wrong = wrong["Frames"]["SENDER"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
            .filter(|f| {
                (f[0] == 1 && u16::from_le_bytes([f[1], f[2]]) == 44)
                    || (f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 488)
            })
            .collect::<Vec<_>>();
        let refused = wrong_use(&held, &wrong_body, now).unwrap().unwrap();
        assert_eq!(refused.len(), source_wrong.len());
        for (packet, source) in refused.iter().zip(source_wrong) {
            assert_eq!(packet.class, source[0]);
            assert_eq!(packet.opcode, u16::from_le_bytes([source[1], source[2]]));
            assert_eq!(packet.body, &source[16..]);
        }
        let paid_globals: Value =
            serde_json::from_str(speech_case["Before"]["Globals"].as_str().unwrap()).unwrap();
        let speech_bytes = STANDARD
            .decode(speech_case["Body"].as_str().unwrap())
            .unwrap();
        let request = speech(&speech_bytes).unwrap().unwrap();
        let source_echo = speech_case["Frames"]["SENDER"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| STANDARD.decode(f.as_str().unwrap()).unwrap())
            .find(|f| f[0] == 0 && u16::from_le_bytes([f[1], f[2]]) == 118)
            .unwrap();
        let group = source_echo[17];
        let channel = source_echo[19];
        let plan = spend_plan(
            &snap(&held, &paid_globals),
            &held,
            &request,
            group,
            channel,
            now,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            plan.row.state().unwrap(),
            actual_row(&speech_case["After"], &owner).state().unwrap()
        );
        assert_eq!(plan.echo, &source_echo[16..]);
        assert_eq!(held.state().unwrap(), actual);
        let mut negatives = Vec::new();
        for (key, value) in [
            ("inventory", json!([])),
            ("inventory", json!([[request.slot, HORN, 2]])),
            (
                "inventory",
                json!([[request.slot, HORN, 1], [request.slot, HORN, 1]]),
            ),
            ("inventory", json!([[2147483648u64, HORN, 1]])),
            ("inventory", json!([[request.slot, HORN, 1], [65, HORN, 1]])),
            (
                "inventory",
                json!([[request.slot, HORN, 1], [367, 3037, 1]]),
            ),
            ("inventory_expansion_stage", json!(1)),
            ("title_actions", json!({"6598":"1"})),
            ("title_actions", json!({"06598":1})),
            ("accepted_quests", json!([TITLE])),
            ("completed_quests", json!([TITLE])),
            ("cera", json!(-1)),
            ("grow_type", json!(1)),
            ("inventory_locks", json!({(request.slot.to_string()):true})),
            (
                "equipment_craft",
                json!({(format!("0{}",request.slot)):{"Item":HORN}}),
            ),
        ] {
            let mut s = actual.clone();
            s[key] = value;
            negatives.push(s);
        }
        for state in &negatives {
            let mut bad = held.clone();
            bad.state_json = state.to_string();
            let before = bad.clone();
            assert!(matches!(
                spend_plan(
                    &snap(&bad, &paid_globals),
                    &bad,
                    &request,
                    group,
                    channel,
                    now
                ),
                Ok(Err(_)) | Err(StoreError::InvalidRecord)
            ));
            assert_eq!(bad, before);
        }
        let mut muted = paid_globals.clone();
        if muted["SocialAccounts"].is_null() {
            muted["SocialAccounts"] = json!({});
        }
        muted["SocialAccounts"][&owner] =
            json!({"Blocks":[],"Standing":{(held.id.to_string()):300}});
        assert!(matches!(
            spend_plan(&snap(&held, &muted), &held, &request, group, channel, now),
            Ok(Err(BAD_STANDING))
        ));
        let mut wrong = held.clone();
        wrong.level = 49;
        assert!(matches!(
            spend_plan(
                &snap(&wrong, &paid_globals),
                &wrong,
                &request,
                group,
                channel,
                now
            ),
            Ok(Err(BAD_OWNER))
        ));
        let mut bad = speech_bytes.clone();
        bad[0] = 61;
        assert_eq!(speech(&bad).unwrap(), Err(BAD_TEXT));
        let mut bad = speech_bytes.clone();
        bad.push(0);
        assert_eq!(speech(&bad).unwrap(), Err(BAD_PACKET));
        let mut bad = speech_bytes.clone();
        bad[7..11].copy_from_slice(&(-1i32).to_le_bytes());
        assert_eq!(speech(&bad).unwrap(), Err(BAD_TEXT));
        assert_eq!(negatives.len(), 15);
        println!(
            "ORDINARY_HORN_GUARDS_PASS actual-paid=1 actual-horn=1 malformed=15 muted-level=2 text=3 candidate-only=2 writes=0"
        );
    }
}
