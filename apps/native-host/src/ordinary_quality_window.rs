//! Original ordinary C44 non-consuming quality box and extractor windows.
//! Campaign quality tools share the existing C81 scope; C44 never consumes a box.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, StoreError},
    town_entry::EntryPacket,
};
use dof100_wire::InventoryRow153;
use serde_json::Value;

const TOOL: u32 = 15;
const EXTRACTOR: u32 = 2600463;
// Exact normal and silver box families already admitted by campaign C81.
const CAMPAIGN_QUALITY_TOOLS: [u32; 4] = [897, 490711025, 490025786, 490710318];

#[derive(Clone, Copy)]
pub(super) struct Request {
    slot: u16,
    instance: u32,
    code: u32,
    tool: u32,
}
pub(super) struct Context {
    pub current: bool,
    pub ordinary: bool,
    pub now: i64,
    pub fixed_revision: Option<i64>,
}

// Match only the source-proven compact ordinary tool. If a wrong item code
// arrives for that same existing own slot, route it to the original deny.
// Other box families are recognized only in the mode with their existing C81.
pub(super) fn recognize(selected: Option<&CharacterRecord>, body: &[u8]) -> Option<Request> {
    recognize_tool(selected, body, TOOL).or_else(|| {
        let request = recognize_campaign_quality(selected, body)?;
        crate::campaign86::configured()
            .is_ok_and(|campaign| campaign.is_some())
            .then_some(request)
    })
}

fn recognize_campaign_quality(selected: Option<&CharacterRecord>, body: &[u8]) -> Option<Request> {
    for tool in CAMPAIGN_QUALITY_TOOLS {
        if let Some(request) = recognize_tool(selected, body, tool) {
            return Some(request);
        }
    }
    None
}

pub(super) fn recognize_extractor(
    selected: Option<&CharacterRecord>,
    body: &[u8],
) -> Option<Request> {
    recognize_tool(selected, body, EXTRACTOR)
}

fn recognize_tool(selected: Option<&CharacterRecord>, body: &[u8], tool: u32) -> Option<Request> {
    if body.len() != 10 {
        return None;
    }
    let req = Request {
        slot: u16::from_le_bytes(body[..2].try_into().ok()?),
        instance: u32::from_le_bytes(body[2..6].try_into().ok()?),
        code: u32::from_le_bytes(body[6..10].try_into().ok()?),
        tool,
    };
    let own_slot = selected.and_then(|r| r.state().ok()).is_some_and(|s| {
        s.get("inventory")
            .and_then(Value::as_array)
            .is_some_and(|items| {
                items.iter().any(|raw| {
                    raw[0].as_i64() == Some(i64::from(req.slot))
                        && raw[1].as_u64() == Some(u64::from(tool))
                })
            })
    });
    (req.code == tool || own_slot).then_some(req)
}

fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn failure(body: &[u8]) -> Vec<EntryPacket> {
    vec![packet(1, 44, crate::pet_rename::item_use_rejection(body))]
}

// Verify only the actual permanent ordinary held item. The legacy base
// consumable scope stays unchanged; the campaign extension uses the same
// canonical bag, slot and position limits as the existing C81 handler.
fn replies(
    row: &CharacterRecord,
    request: Request,
    now: i64,
    campaign: bool,
) -> Result<Option<Vec<EntryPacket>>, StoreError> {
    let tool = request.tool;
    if request.code != tool || row.level == 0 {
        return Ok(None);
    }
    let state = row.state()?;
    let base_slot = (65..=96).contains(&request.slot);
    if tool == EXTRACTOR {
        if !base_slot {
            return Ok(None);
        }
    } else if tool != TOOL || !base_slot {
        let slot = i32::from(request.slot);
        let extra = crate::tutorial_flags::expansion(&state);
        if !campaign
            || !(tool == TOOL || CAMPAIGN_QUALITY_TOOLS.contains(&tool))
            || state.get("inventory_expansion_stage").is_some_and(|v| {
                !v.is_null() && !matches!(v.as_i64(), Some(0..=3))
            })
            || !((3..=8).contains(&slot) || (65..=96 + extra).contains(&slot))
            || !crate::ordinary_starter_disassembly::canonical_inventory(&state, now, true)
            || !crate::ordinary_starter_disassembly::canonical_position_metadata(&state)
            || !crate::main_bag_moves::gear_positions_known(&state, &[slot])
        {
            return Ok(None);
        }
    }
    // Fixed ExpertJobs.CanExtract source rule, restricted to the actual
    // verified existing alchemy rank1. Never learn or change a profession.
    if tool == EXTRACTOR
        && !state.get("expert_job").is_some_and(|job| {
            job.is_object() && job["id"].as_i64() == Some(2) && job["level"].as_i64() == Some(1)
        })
    {
        return Ok(None);
    }
    let slot = i32::from(request.slot);
    if crate::tutorial_flags::locked(&state, slot)
        || crate::period_inventory::voucher_days(i64::from(tool)) != 0
        || crate::period_inventory::classify(i64::from(tool)) != 0
        || crate::repair_catalog::max_durability(tool)? != 0
        || [
            "unsealed",
            "durability",
            "equipment_craft",
            "change_ability",
            "adventure_item_expiry",
        ]
        .iter()
        .any(|name| {
            state.get(*name).is_some_and(|v| {
                !v.is_null()
                    && v.as_object().is_none_or(|m| {
                        m.keys().any(|key| {
                            key.trim().parse::<i32>().ok() == Some(slot)
                                || crate::personal_cargo::display_slot(key) == Some(slot)
                        })
                    })
            })
        })
    {
        return Ok(None);
    }
    let Some(raw) = state.get("inventory").and_then(Value::as_array) else {
        return Ok(None);
    };
    let mut rows = raw
        .iter()
        .filter(|r| r[0].as_i64() == Some(i64::from(slot)));
    let Some(held) = rows
        .next()
        .and_then(Value::as_array)
        .filter(|r| r.len() == 3)
    else {
        return Ok(None);
    };
    if rows.next().is_some() || held[1].as_u64() != Some(u64::from(tool)) {
        return Ok(None);
    }
    let Some(count) = held[2]
        .as_i64()
        .filter(|&n| (1..=i64::from(i32::MAX)).contains(&n))
    else {
        return Ok(None);
    };
    if tool == EXTRACTOR && count != 1 {
        return Ok(None);
    }
    let bag = crate::tutorial_flags::inventory(&state, now);
    if bag.iter().filter(|v| v.0 == slot).count() != 1
        || !bag.contains(&(slot, i64::from(tool), count))
    {
        return Ok(None);
    }
    let mut ack = vec![1];
    ack.extend(request.slot.to_le_bytes());
    ack.push(0);
    ack.extend(request.instance.to_le_bytes());
    ack.extend(tool.to_le_bytes());
    // Source UpdateItem14 uses the same unchanged quantity. This is a
    // verified non-equipment slot with no seal, durability or craft metadata.
    let mut update = vec![0, 1, 0];
    update.extend(
        InventoryRow153 {
            slot: request.slot,
            template: tool,
            quantity: count as u32,
            attributes: [0; 143],
        }
        .encode(),
    );
    Ok(Some(vec![packet(1, 44, ack), packet(0, 14, update)]))
}

pub(super) fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    request: Request,
    body: &[u8],
    context: Context,
) -> Result<Vec<EntryPacket>, StoreError> {
    let deny = || Ok(failure(body));
    let Some(selected) = selected.filter(|_| context.current && context.ordinary) else {
        return deny();
    };
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(v) => v,
        Err(StoreError::InvalidRecord | StoreError::RevisionConflict | StoreError::Unavailable) => {
            return deny();
        }
        Err(err) => return Err(err),
    };
    let owner = &selected.account_id;
    if snapshot
        .globals
        .get("AccountFixedMaterials")
        .and_then(Value::as_object)
        .and_then(|m| m.get(owner))
        .is_none()
        || crate::legacy_fixed::blocked(&snapshot.globals, owner)
        || snapshot
            .globals
            .get("AccountFixedMaterialBlocks")
            .is_some_and(|v| !v.is_null() && !v.is_object())
        || crate::selection_session::fixed_view_revision(&snapshot, owner).ok()
            != Some(context.fixed_revision)
    {
        return deny();
    }
    let mut rows = snapshot
        .characters
        .iter()
        .filter(|r| r.id == selected.id && r.account_id == *owner);
    let Some(physical) = rows.next() else {
        return deny();
    };
    if rows.next().is_some() {
        return deny();
    }
    let runtime = if selected.state_json == physical.state_json {
        match crate::selection_switch::source_selected_runtime(&snapshot, selected) {
            Ok(row) => row,
            Err(_) => return deny(),
        }
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &runtime)
        .as_ref()
        .ok()
        != Some(physical)
    {
        return deny();
    }
    // The observed ordinary tool is on the actual physical row, not a
    // projected account pool row. No save API or timer is called.
    let campaign = crate::campaign86::configured().is_ok_and(|v| v.is_some());
    match replies(physical, request, context.now, campaign) {
        Ok(Some(packets)) => Ok(packets),
        _ => deny(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const NOW: i64 = 1798300000;
    fn fixture() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "detached-window".into(),
            slot: 0,
            name: "detached".into(),
            job: 0,
            level: 1,
            state_json:
                json!({"inventory":[[65,15,2],[66,15,1]],"inventory_locks":{"66":true},"gold":0})
                    .to_string(),
            favorite_slot: 0,
            other: Default::default(),
        }
    }
    fn body(slot: u16, instance: u32, code: u32) -> Vec<u8> {
        let mut out = slot.to_le_bytes().to_vec();
        out.extend(instance.to_le_bytes());
        out.extend(code.to_le_bytes());
        out
    }
    #[test]
    fn original_quality_tool_unchanged_count_and_no_consuming_path() {
        let row = fixture();
        for instance in [42, 43, 49] {
            let request = body(65, instance, TOOL);
            let req = recognize(Some(&row), &request).unwrap();
            let packets = replies(&row, req, NOW, false).unwrap().unwrap();
            let mut expected = vec![1, 65, 0, 0];
            expected.extend(instance.to_le_bytes());
            expected.extend(TOOL.to_le_bytes());
            assert_eq!(
                packets
                    .iter()
                    .map(|f| (f.class, f.opcode))
                    .collect::<Vec<_>>(),
                [(1, 44), (0, 14)]
            );
            assert_eq!(packets[0].body, expected);
            assert_eq!(
                packets[1].body[..13],
                [0, 1, 0, 65, 0, 15, 0, 0, 0, 2, 0, 0, 0]
            );
            assert_eq!(packets[1].body.len(), 156);
            assert!(packets[1].body[13..].iter().all(|&v| v == 0));
        }
        assert_eq!(row, fixture());
    }
    #[test]
    fn original_quality_tool_denials_echo_compact_fields_without_state_changes() {
        let row = fixture();
        for (slot, instance, code) in [
            (66, 44, 15),
            (67, 45, 15),
            (65, 46, 16),
            (65, 47, 0),
            (3, 48, 15),
            (97, 49, 15),
        ] {
            let req = body(slot, instance, code);
            let parsed = recognize(Some(&row), &req).unwrap();
            assert!(replies(&row, parsed, NOW, false).unwrap().is_none());
            let packets = failure(&req);
            let mut expected = vec![0, 20, 0, 0];
            expected.extend(instance.to_le_bytes());
            expected.extend(code.to_le_bytes());
            assert_eq!(packets.len(), 1);
            assert_eq!((packets[0].class, packets[0].opcode), (1, 44));
            assert_eq!(packets[0].body, expected);
        }
        assert!(recognize_campaign_quality(Some(&row), &body(69, 1, 898)).is_none());
        assert!(recognize(Some(&row), &[0; 15]).is_none());
        assert!(recognize(None, &body(65, 1, TOOL)).is_some());
        for mutation in ["duplicate", "raw", "expiry", "seal", "nul-seal", "count"] {
            let mut altered = row.clone();
            let mut state = altered.state().unwrap();
            match mutation {
                "duplicate" => state["inventory"]
                    .as_array_mut()
                    .unwrap()
                    .push(json!([65, 15, 1])),
                "raw" => state["inventory"][0] = json!([65, 15, 2, 99]),
                "expiry" => state["adventure_item_expiry"] = json!({"65":[15,NOW+1]}),
                "seal" => state["unsealed"] = json!({"65":{}}),
                "nul-seal" => state["unsealed"] = json!({"65\u{0000}":{}}),
                "count" => state["inventory"][0][2] = json!(0),
                _ => unreachable!(),
            }
            altered.state_json = state.to_string();
            let request = recognize(Some(&altered), &body(65, 42, TOOL)).unwrap();
            assert!(replies(&altered, request, NOW, false).unwrap().is_none());
        }
        assert_eq!(row, fixture());
    }
    #[test]
    fn campaign_quality_windows_match_existing_confirmation_scope() {
        for tool in std::iter::once(TOOL).chain(CAMPAIGN_QUALITY_TOOLS) {
            for (slot, expansion) in [(3, 0), (65, 0), (104, 1), (120, 3)] {
                let mut row = fixture();
                row.state_json =
                    json!({"inventory":[[slot,tool,2]],"inventory_expansion_stage":expansion})
                        .to_string();
                let original = row.clone();
                let raw = body(slot, 42, tool);
                let request = if tool == TOOL {
                    recognize_tool(Some(&row), &raw, TOOL)
                } else {
                    recognize_campaign_quality(Some(&row), &raw)
                }
                .unwrap();
                let packets = replies(&row, request, NOW, true).unwrap().unwrap();
                let mut expected = vec![1];
                expected.extend(slot.to_le_bytes());
                expected.push(0);
                expected.extend(42_u32.to_le_bytes());
                expected.extend(tool.to_le_bytes());
                assert_eq!(packets[0].body, expected);
                assert_eq!((packets[0].class, packets[0].opcode), (1, 44));
                assert_eq!((packets[1].class, packets[1].opcode), (0, 14));
                assert_eq!(packets[1].body.len(), 156);
                assert_eq!(&packets[1].body[3..5], &slot.to_le_bytes());
                assert_eq!(&packets[1].body[5..9], &tool.to_le_bytes());
                assert_eq!(&packets[1].body[9..13], &2_u32.to_le_bytes());
                assert!(packets[1].body[13..].iter().all(|&v| v == 0));
                if tool != TOOL || slot != 65 {
                    assert!(replies(&row, request, NOW, false).unwrap().is_none());
                }
                assert_eq!(row, original);
            }
        }
    }

    #[test]
    fn campaign_quality_windows_reject_noncanonical_or_unheld_tools() {
        let tool = CAMPAIGN_QUALITY_TOOLS[0];
        let mut row = fixture();
        for (slot, expansion) in [(2, 0), (9, 0), (97, 0), (105, 1), (97, -1), (97, 4)] {
            row.state_json =
                json!({"inventory":[[slot,tool,2]],"inventory_expansion_stage":expansion})
                    .to_string();
            let request = recognize_campaign_quality(Some(&row), &body(slot, 42, tool)).unwrap();
            assert!(replies(&row, request, NOW, true).unwrap().is_none());
        }
        for state in [
            json!({"inventory":[[3,tool,2]],"inventory_locks":{"3":true}}),
            json!({"inventory":[[3,tool,2]],"sort_lock":{"03":true}}),
            json!({"inventory":[[3,tool,2]],"adventure_item_expiry":{"3":[tool,NOW+1]}}),
            json!({"inventory":[[3,tool,2]],"equipment_craft":{"3":{"Item":tool}}}),
            json!({"inventory":[[3,tool,2],[3,tool,2]]}),
            json!({"inventory":[[3,tool,2,0]]}),
            json!({"inventory":[[3,tool,0]]}),
            json!({"inventory":[[4,tool,2]]}),
            json!({"inventory":[[3,tool,2]],"inventory_expansion_stage":"1"}),
        ] {
            row.state_json = state.to_string();
            let request = recognize_campaign_quality(Some(&row), &body(3, 42, tool)).unwrap();
            assert!(replies(&row, request, NOW, true).unwrap().is_none());
            assert_eq!(row.state().unwrap(), state);
        }
        row.state_json = json!({"inventory":[[3,tool,2]]}).to_string();
        let wrong = recognize_campaign_quality(Some(&row), &body(3, 42, 999)).unwrap();
        assert!(replies(&row, wrong, NOW, true).unwrap().is_none());
        assert!(recognize_campaign_quality(None, &body(3, 42, 490025682)).is_none());
    }

    #[test]
    fn original_extractor_window_requires_existing_ordinary_job_and_keeps_tool() {
        let mut row = fixture();
        row.level = 30;
        row.state_json = json!({
            "inventory": [[65, EXTRACTOR, 1], [66, EXTRACTOR, 1]],
            "inventory_locks": {"66": true},
            "expert_job": {"id": 2, "level": 1, "exp": 5}
        })
        .to_string();
        let original = row.clone();
        let raw = body(65, 42, EXTRACTOR);
        assert!(recognize(Some(&row), &raw).is_none());
        let request = recognize_extractor(Some(&row), &raw).unwrap();
        let packets = replies(&row, request, NOW, false).unwrap().unwrap();
        let mut ack = vec![1, 65, 0, 0];
        ack.extend(42_u32.to_le_bytes());
        ack.extend(EXTRACTOR.to_le_bytes());
        assert_eq!((packets[0].class, packets[0].opcode), (1, 44));
        assert_eq!(packets[0].body, ack);
        let mut update = vec![0, 1, 0, 65, 0];
        update.extend(EXTRACTOR.to_le_bytes());
        update.extend(1_u32.to_le_bytes());
        update.extend([0_u8; 143]);
        assert_eq!((packets[1].class, packets[1].opcode), (0, 14));
        assert_eq!(packets[1].body, update);
        assert_eq!(row, original);
        for (slot, code) in [
            (66, EXTRACTOR),
            (67, EXTRACTOR),
            (65, 15),
            (65, 0),
            (97, EXTRACTOR),
        ] {
            let request = recognize_extractor(Some(&row), &body(slot, 43, code)).unwrap();
            assert!(replies(&row, request, NOW, false).unwrap().is_none());
        }
        for job in [
            Value::Null,
            json!({"id":1,"level":1}),
            json!({"id":2,"level":0}),
            json!({"id":2,"level":2}),
            json!({"id":"2","level":1}),
            json!({"id":2,"level":"1"}),
        ] {
            let mut altered = row.clone();
            let mut state = altered.state().unwrap();
            state["expert_job"] = job;
            altered.state_json = state.to_string();
            assert!(replies(&altered, request, NOW, false).unwrap().is_none());
        }
        let mut wrong_count = row.clone();
        let mut state = wrong_count.state().unwrap();
        state["inventory"][0][2] = json!(2);
        wrong_count.state_json = state.to_string();
        assert!(replies(&wrong_count, request, NOW, false).unwrap().is_none());
        assert!(recognize_extractor(Some(&row), &body(69, 1, 2600464)).is_none());
        assert_eq!(row, original);
    }
}
