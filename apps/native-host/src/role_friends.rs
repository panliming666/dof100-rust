//! Role-owned friend records. Presence is supplied only by the currently
//! bound local server peers, never by the client's requested target name.
use crate::store::{
    CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand, StoreError,
};
use dof100_domain::native_encoded_name::{
    VERIFIED_NATIVE_NAME_PROFILE_ID, VerifiedNativeNameProfile,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn codec() -> Result<VerifiedNativeNameProfile, StoreError> {
    VerifiedNativeNameProfile::require(VERIFIED_NATIVE_NAME_PROFILE_ID).map_err(|_| invalid())
}
pub fn ids(row: &CharacterRecord) -> Result<Vec<u32>, StoreError> {
    let state = row.state()?;
    let Some(value) = state.get("role_friends") else {
        return Ok(Vec::new());
    };
    let entries = value.as_array().ok_or_else(invalid)?;
    if entries.len() > 100 {
        return Err(invalid());
    }
    let mut seen = BTreeSet::new();
    entries
        .iter()
        .map(|value| {
            let id = value
                .as_i64()
                .and_then(|id| u32::try_from(id).ok())
                .filter(|id| *id > 0 && *id <= i32::MAX as u32)
                .ok_or_else(invalid)?;
            if !seen.insert(id) {
                return Err(invalid());
            }
            Ok(id)
        })
        .collect()
}
pub fn includes(row: &CharacterRecord, character: u16) -> Result<bool, StoreError> {
    Ok(ids(row)?.contains(&u32::from(character)))
}
pub fn request(opcode: u16, body: &[u8], group: u8) -> Result<Option<String>, StoreError> {
    let at = match opcode {
        290 => 2,
        291 => 0,
        _ => return Ok(None),
    };
    let Some(&origin) = body.get(at) else {
        return Ok(None);
    };
    if origin != 0 && origin != group {
        return Ok(None);
    }
    let at = at + 1;
    let Some(length) = body
        .get(at..at + 4)
        .map(|bytes| u32::from_le_bytes(bytes.try_into().expect("length")))
    else {
        return Ok(None);
    };
    let length = length as usize;
    if length == 0 || length > 30 || body.len() < at + 4 + length {
        return Ok(None);
    }
    let end = at + 4 + length;
    if body.len() - end >= 16 || body[end..].iter().any(|&b| b != 0) {
        return Ok(None);
    }
    Ok(codec()?.decode_nonblank_text(&body[at + 4..end], 30).ok())
}
#[derive(Debug, PartialEq)]
pub enum EditPlan {
    Reject,
    Unchanged,
    Save(CharacterRecord),
}
pub fn plan(
    snapshot: &NativeAccountSnapshot,
    owner: &CharacterRecord,
    all: &[CharacterRecord],
    target_name: &str,
    add: bool,
) -> Result<EditPlan, StoreError> {
    if owner.account_id != snapshot.account.id
        || !snapshot.characters.iter().any(|r| r == owner)
        || !all.iter().any(|r| r == owner)
    {
        return Ok(EditPlan::Reject);
    }
    let codec = codec()?;
    let Ok(raw) = codec.encode_text(target_name) else {
        return Ok(EditPlan::Reject);
    };
    if codec.decode_nonblank_text(&raw, 30).is_err() {
        return Ok(EditPlan::Reject);
    }
    let mut matches = all.iter().filter(|row| row.name == target_name);
    let Some(target) = matches.next() else {
        return Ok(EditPlan::Reject);
    };
    if target.id == owner.id || matches.next().is_some() {
        return Ok(EditPlan::Reject);
    }
    let target = u32::from(target.id);
    let mut current = ids(owner)?;
    current.retain(|id| all.iter().any(|r| u32::from(r.id) == *id));
    let present = current.contains(&target);
    if add == present {
        return Ok(EditPlan::Unchanged);
    }
    if add {
        if current.len() >= 100 {
            return Ok(EditPlan::Reject);
        }
        current.push(target);
    } else {
        current.retain(|id| *id != target);
    }
    let mut next = owner.clone();
    let mut state = owner.state()?;
    state["role_friends"] = json!(current);
    next.state_json = state.to_string();
    Ok(EditPlan::Save(next))
}
pub struct Edit {
    pub ok: bool,
    pub saved: Option<PreparedSessionCommand>,
}
pub fn execute(
    store: &NativeMysqlStore,
    owner: &CharacterRecord,
    target_name: &str,
    add: bool,
) -> Result<Edit, StoreError> {
    let (snapshot, all) = store.account_snapshot_with_all_characters(&owner.account_id)?;
    let Some(current) = snapshot.characters.iter().find(|row| row.id == owner.id) else {
        return Ok(Edit {
            ok: false,
            saved: None,
        });
    };
    match plan(&snapshot, current, &all, target_name, add)? {
        EditPlan::Reject => Ok(Edit {
            ok: false,
            saved: None,
        }),
        EditPlan::Unchanged => Ok(Edit {
            ok: true,
            saved: None,
        }),
        EditPlan::Save(next) => {
            match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
                Ok(saved) => Ok(Edit {
                    ok: true,
                    saved: Some(saved),
                }),
                Err(StoreError::Unavailable | StoreError::RevisionConflict) => Ok(Edit {
                    ok: false,
                    saved: None,
                }),
                Err(error) => Err(error),
            }
        }
    }
}
fn growth(row: &CharacterRecord) -> Result<u8, StoreError> {
    let state = row.state()?;
    let value = state
        .get("grow_type")
        .map_or(Some(0), Value::as_u64)
        .and_then(|v| u8::try_from(v).ok())
        .ok_or_else(invalid)?;
    Ok(if matches!(row.job, 9 | 10) && value & 15 == 1 {
        value & 0xf0
    } else {
        value
    })
}
pub fn list_body(
    owner: &CharacterRecord,
    all: &[CharacterRecord],
    origin: u8,
    presence: impl Fn(&CharacterRecord) -> Option<(u8, u16)>,
) -> Result<Vec<u8>, StoreError> {
    let ids = ids(owner)?.into_iter().collect::<BTreeSet<_>>();
    let mut friends = all
        .iter()
        .filter(|r| ids.contains(&u32::from(r.id)))
        .collect::<Vec<_>>();
    friends.sort_by(|a, b| a.name.encode_utf16().cmp(b.name.encode_utf16()));
    let codec = codec()?;
    let mut out = vec![0; 4];
    out.extend((friends.len() as u32).to_le_bytes());
    for row in friends {
        let (group, channel) = presence(row).unwrap_or((origin, 0));
        out.push(group);
        out.extend(channel.to_le_bytes());
        let name = codec.encode_text(&row.name).map_err(|_| invalid())?;
        if name.len() > 30 || row.name.chars().any(char::is_control) {
            return Err(invalid());
        }
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name);
        out.push(row.level);
        out.extend(u32::from(row.job).to_le_bytes());
        out.push(growth(row)?);
        out.extend([0; 11]);
    }
    Ok(out)
}
