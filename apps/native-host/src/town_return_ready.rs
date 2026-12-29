//! c1 dungeon-return readiness, distinct from the first-login hook.
use crate::{
    avatar_inventory, pet_inventory,
    skill_switch_projection::SwitchLoadout,
    store::{CharacterRecord, StoreError},
    town_entry::EntryPacket,
};
use serde_json::Value;

/// The original typed account's signed value is displayed without the upgrade
/// operation's 0..4 clamp. Reading never creates or saves an account record.
pub fn gauge(globals: &Value, owner: &str) -> Result<i32, StoreError> {
    let Some(accounts) = globals
        .get("AdventureAccounts")
        .filter(|value| !value.is_null())
    else {
        return Ok(0);
    };
    let accounts = accounts.as_object().ok_or(StoreError::InvalidRecord)?;
    let Some(account) = accounts.get(owner).filter(|value| !value.is_null()) else {
        return Ok(0);
    };
    let account = account.as_object().ok_or(StoreError::InvalidRecord)?;
    account.get("UniqueGauge").map_or(Ok(0), |value| {
        value
            .as_i64()
            .and_then(|number| i32::try_from(number).ok())
            .ok_or(StoreError::InvalidRecord)
    })
}

/// Source consumes the login marker before getters/publication, while both
/// return flags remain set until the complete sequence succeeds.
pub fn begin(
    marker: &mut Option<i64>,
    selected: bool,
    phase: &str,
    pending: bool,
    need_resend: bool,
    opcode: u16,
    body: &[u8],
) -> bool {
    let movement =
        need_resend && (opcode == 35 && body.len() == 7 || opcode == 623 && body.len() == 13);
    if selected && phase == "Town" && pending && (movement || matches!(opcode, 143 | 1715)) {
        *marker = None;
        true
    } else {
        false
    }
}

fn packet(opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class: 0,
        opcode,
        body,
        compressed: false,
    }
}

/// Each loader is called only after the preceding frame was published. In
/// particular UniqueGauge is read after the avatar bag and before ActiveSwitch.
pub fn publish<A, G, S, P>(
    row: &CharacterRecord,
    now: i64,
    mut actor: A,
    mut read_gauge: G,
    mut active_switch: S,
    mut send: P,
) -> Result<(), StoreError>
where
    A: FnMut(bool) -> Result<Vec<u8>, StoreError>,
    G: FnMut() -> Result<i32, StoreError>,
    S: FnMut() -> Result<SwitchLoadout, StoreError>,
    P: FnMut(EntryPacket) -> Result<(), StoreError>,
{
    let pets = pet_inventory::read_pets(row)?;
    send(packet(105, pet_inventory::pet_details_body(&pets)?))?;
    send(packet(13, pet_inventory::pet_bag_body(&pets)?))?;
    let (worn, weapon) = crate::worn_inventory::ordinary_worn13_and_weapon14(row, now)?;
    send(packet(13, worn))?;
    send(packet(14, weapon))?;
    send(packet(2, actor(false)?))?;
    send(packet(2, actor(true)?))?;
    send(packet(13, avatar_inventory::bag_body(row, now)?))?;
    send(packet(1929, read_gauge()?.to_le_bytes().to_vec()))?;
    for packet in crate::skill_switch_c1::inventory_packets(&active_switch()?) {
        send(packet)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::{cell::RefCell, collections::BTreeMap};
    fn row() -> CharacterRecord {
        CharacterRecord {
            id: 1,
            account_id: "owner".into(),
            slot: 0,
            name: "Ready".into(),
            level: 1,
            job: 0,
            state_json: "{}".into(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }
    #[test]
    fn gauge_is_signed_unclamped_owner_isolated_and_read_only() {
        for value in [i32::MIN, -1, 0, 4, 37, i32::MAX] {
            let globals = json!({"AdventureAccounts":{"owner":{"UniqueGauge":value},"peer":{"UniqueGauge":3}}});
            let before = globals.clone();
            assert_eq!(gauge(&globals, "owner").unwrap(), value);
            assert_eq!(gauge(&globals, "peer").unwrap(), 3);
            assert_eq!(gauge(&globals, "absent").unwrap(), 0);
            assert_eq!(globals, before);
        }
        assert_eq!(gauge(&json!({}), "owner").unwrap(), 0);
        assert_eq!(
            gauge(&json!({"AdventureAccounts":{"owner":null}}), "owner").unwrap(),
            0
        );
    }
    #[test]
    fn only_return_ready_consumes_marker_and_gauge_loader_is_lazy() {
        let mut marker = Some(123);
        assert!(!begin(&mut marker, true, "Town", false, true, 1715, &[]));
        assert_eq!(marker, Some(123));
        assert!(!begin(&mut marker, true, "Town", true, true, 1929, &[]));
        assert!(!begin(&mut marker, true, "Town", true, true, 35, &[0; 6]));
        assert!(begin(&mut marker, true, "Town", true, true, 35, &[0; 7]));
        assert_eq!(marker, None);
        for fail_at in 1..=10 {
            let log = RefCell::new(Vec::<String>::new());
            let mut sent = 0;
            let result = publish(
                &row(),
                1_800_000_000,
                |detail| {
                    log.borrow_mut().push(format!("actor:{detail}"));
                    Ok(vec![u8::from(detail)])
                },
                || {
                    log.borrow_mut().push("gauge".into());
                    Ok(37)
                },
                || {
                    log.borrow_mut().push("switch".into());
                    Ok(SwitchLoadout {
                        skill: 1,
                        parts: vec![],
                    })
                },
                |packet| {
                    sent += 1;
                    log.borrow_mut().push(format!("send:{}", packet.opcode));
                    if sent == fail_at {
                        Err(StoreError::Unavailable)
                    } else {
                        Ok(())
                    }
                },
            );
            assert_eq!(result, Err(StoreError::Unavailable));
            let log = log.borrow();
            assert_eq!(log.contains(&"gauge".into()), fail_at >= 8);
            assert_eq!(log.contains(&"switch".into()), fail_at >= 9);
        }
    }
}
