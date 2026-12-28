//! Current owner's ordinary adventure-collection display selection.
use super::*;
use crate::{
    adventure_session::AdventureSession, store::NativeMysqlStore, town_entry::EntryPacket,
};

pub struct DisplayScope<'a> {
    pub row: &'a CharacterRecord,
    pub cache: &'a AdventureSession,
    pub opcode: u16,
    pub body: &'a [u8],
    pub group: u8,
    pub now: i64,
}

pub struct PreparedDisplayEdit {
    pub snapshot: NativeAccountSnapshot,
    pub packets: Vec<EntryPacket>,
}

fn member_ack(row: &CharacterRecord, now: i64) -> Result<Vec<u8>, StoreError> {
    let mut member = [0u8; 52];
    member[0] = row.job;
    member[1] = branch(row)?;
    u32_at(&mut member, 4, collection_weapon(row, now)?);
    i32_at(&mut member, 8, i32::from(row.id));
    let name = encoded_prefix(&row.name, 29)?;
    member[12..12 + name.len()].copy_from_slice(&name);
    member[42] = row.level.clamp(1, 100);
    member[44..46].copy_from_slice(&u16::from(stage(row)?).to_le_bytes());
    let mut ack = vec![1];
    ack.extend(3u32.to_le_bytes());
    ack.extend([255, 0, 0]);
    ack.extend(52u32.to_le_bytes());
    ack.extend(member);
    Ok(ack)
}

/// Reuse the read-only C1468 candidate eligibility and sorting for editing.
/// Set uses the exact account's current group and an existing eligible role;
/// clear removes only that collection key and retains the default candidate.
pub fn warm_display_edit(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    scope: DisplayScope<'_>,
) -> Result<Option<PreparedDisplayEdit>, StoreError> {
    let DisplayScope {
        row,
        cache,
        opcode,
        body,
        group,
        now,
    } = scope;
    let (query, target) = match (opcode, body) {
        (1469, [provided, a, b, c, d, job, grow]) if *provided == group && *job < 16 => {
            let Ok(id) = u16::try_from(i32::from_le_bytes([*a, *b, *c, *d])) else {
                return Ok(None);
            };
            if id == 0 {
                return Ok(None);
            }
            ([*job, *grow], Some(id))
        }
        (1470, [job, grow]) if *job < 16 => ([*job, *grow & 15], None),
        _ => return Ok(None),
    };
    if crate::adventure_day::warm_owner_overview(snapshot, row, cache, now)?.is_none() {
        return Ok(None);
    }
    let candidates = candidate_rows(&snapshot.characters, &row.account_id, &query)?;
    let Some((chosen, _)) = candidates
        .into_iter()
        .find(|(member, _)| target.is_none_or(|id| member.id == id))
    else {
        return Ok(None);
    };
    // Current native collection profile uses its ordinary weapon projection.
    // Do not claim parity for a historical expired-growth display row until
    // that profile path is independently verified.
    for member in &snapshot.characters {
        if member.level >= 90 {
            let state = member.state()?;
            let raw = state
                .get("equipment")
                .and_then(Value::as_array)
                .and_then(|rows| {
                    rows.iter()
                        .find(|r| r.get(0).and_then(Value::as_i64) == Some(11))
                })
                .and_then(|r| r.get(1))
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32;
            if raw != collection_weapon(member, now)? {
                return Ok(None);
            }
        }
    }
    let previous = snapshot
        .globals
        .get("AdventureAccounts")
        .and_then(|v| v.get(&row.account_id))
        .ok_or(StoreError::InvalidRecord)?;
    let mut data = crate::adventure_account::normalized_account(Some(previous), now)?;
    if data["Display"].is_null() {
        data["Display"] = serde_json::json!({});
    }
    let display = data["Display"]
        .as_object_mut()
        .ok_or(StoreError::InvalidRecord)?;
    let key = (u16::from(chosen.job) * 16 + u16::from(branch(chosen)?)).to_string();
    if let Some(id) = target {
        display.insert(key, serde_json::json!(id));
    } else {
        display.shift_remove(&key);
    }
    data = crate::adventure_account::account_challenges(Some(previous), &data, now)?;
    let mut next = snapshot.clone();
    next.globals["AdventureAccounts"][&row.account_id] = data;
    let profile = NativeAdventureProfile::from_snapshot(&next, now)?;
    let ack = if target.is_some() {
        member_ack(chosen, now)?
    } else {
        vec![1]
    };
    let packets = vec![
        EntryPacket {
            class: 1,
            opcode,
            body: ack,
            compressed: false,
        },
        EntryPacket {
            class: 0,
            opcode: 1331,
            body: profile.info_body(row.id, false)?,
            compressed: false,
        },
    ];
    let physical = snapshot
        .characters
        .iter()
        .find(|r| r.id == row.id && r.account_id == row.account_id)
        .ok_or(StoreError::InvalidRecord)?;
    // Original SetAdventureDisplay always calls SaveAdventureData for an
    // eligible request, even when the setting already matches.
    let saved = store.save_native_world_stage(snapshot, physical, &next.globals, true)?;
    Ok(Some(PreparedDisplayEdit {
        snapshot: saved.snapshot,
        packets,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: u16, level: u8, grow: u8) -> CharacterRecord {
        CharacterRecord {
            id,
            account_id: "owner".into(),
            slot: id,
            name: "member".into(),
            level,
            job: 0,
            state_json: serde_json::json!({"grow_type":grow,"equipment":[]}).to_string(),
            favorite_slot: 0,
            other: BTreeMap::new(),
        }
    }

    #[test]
    fn original_candidate_sort_and_display_ack_shape() {
        let rows = vec![role(1, 90, 0x21), role(2, 100, 0x31), role(3, 89, 0x31)];
        let eligible = candidate_rows(&rows, "owner", &[0, 0x21]).unwrap();
        assert_eq!(
            eligible.iter().map(|(r, _)| r.id).collect::<Vec<_>>(),
            [2, 1]
        );
        let third = candidate_rows(&rows, "owner", &[0, 0x31]).unwrap();
        assert_eq!(third.iter().map(|(r, _)| r.id).collect::<Vec<_>>(), [2]);
        assert!(candidate_rows(&rows, "other", &[0, 0x21]).is_err());
        let ack = member_ack(&rows[0], 0).unwrap();
        assert_eq!(ack.len(), 64);
        assert_eq!(&ack[..12], &[1, 3, 0, 0, 0, 255, 0, 0, 52, 0, 0, 0]);
        assert_eq!(&ack[20..24], &1i32.to_le_bytes());
        assert_eq!(ack[54], 90);
        assert_eq!(&ack[56..58], &2u16.to_le_bytes());
    }
}
