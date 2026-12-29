//! Original C28 shortcut moves and C331 complete command-map replacement.
//! Planning is separate from the single native CommitSkillPlan/CommitCharacterState
//! save boundary. An ACK is never returned before the durable outcome.
use crate::{
    selection_switch::commit_projection,
    skills::{NativeTpCatalog, learned_skills, normalized_grow},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
};
use base64::{Engine, engine::general_purpose::STANDARD};
use dof100_domain::native_skill_source_metadata::original_skill_source_metadata;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug)]
pub struct SkillEditPlan {
    pub next: Option<CharacterRecord>,
    pub ack: Vec<u8>,
}

fn failure(op: u16) -> SkillEditPlan {
    SkillEditPlan {
        next: None,
        ack: vec![0, if op == 331 { 250 } else { 20 }, 0],
    }
}

fn move_slot(row: &CharacterRecord, body: &[u8]) -> Result<SkillEditPlan, StoreError> {
    if !(8..=12).contains(&body.len())
        || !matches!(body[0], 0 | 1 | 255)
        || body[3..7] != [255; 4]
        || body[7] != 0
        || body[1] == 255
    {
        return Ok(failure(28));
    }
    let [tree, src, dst] = [body[0], body[1], body[2]];
    let mut skills = learned_skills(row)?;
    let src = u32::from(src);
    let dst = u32::from(dst);
    // Source iterates the stored insertion order; the last skill in a
    // duplicate legacy slot wins. It sorts by ID only for the saved array.
    let from = skills.iter().rposition(|&(_, _, slot)| slot == src);
    let to = (dst != 255)
        .then(|| skills.iter().rposition(|&(_, _, slot)| slot == dst))
        .flatten();
    let ack = vec![1, tree, src as u8, dst as u8];
    match (from, to) {
        (None, None) => return Ok(SkillEditPlan { next: None, ack }),
        (Some(a), Some(b)) => {
            skills[a].2 = dst;
            skills[b].2 = src;
        }
        (Some(a), None) => {
            let next = if dst == 255 {
                if src >= 102 {
                    Some(src)
                } else {
                    (102..=254).find(|slot| !skills.iter().any(|&(_, _, s)| s == *slot))
                }
            } else {
                Some(dst)
            };
            let Some(next) = next else {
                return Ok(failure(28));
            };
            skills[a].2 = next;
        }
        (None, Some(b)) => skills[b].2 = src,
    }
    if skills.len() > 255 {
        return Ok(failure(28));
    }
    skills.sort_by_key(|&(id, _, _)| id);
    let mut state = row.state()?;
    let spent = state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    state["skills"] = json!(skills);
    state["sp_spent"] = json!(spent);
    let mut next = row.clone();
    next.state_json = state.to_string();
    // Unlike C331, source CommitSkillPlan is attempted even on a same-slot
    // move with a skill. The world revision advances even if JSON is equal.
    Ok(SkillEditPlan {
        next: Some(next),
        ack,
    })
}

fn legal_command(keys: &[u8]) -> bool {
    (1..=5).contains(&keys.len())
        && !(keys.len() == 1 && matches!(keys[0], 5 | 6))
        && matches!(keys[keys.len() - 1], 4 | 5 | 6 | 8)
        && keys[..keys.len() - 1]
            .iter()
            .all(|&key| key != 7 && key <= 12)
}

/// Original System.Text.Json byte[] accepts four ASCII whitespace characters.
/// Alphabet, padding and unused bits remain strict; reading preserves raw JSON.
pub fn decode_command_bytes(encoded: &str) -> Result<Vec<u8>, StoreError> {
    let compact: Vec<u8> = encoded
        .bytes()
        .filter(|byte| !matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
        .collect();
    STANDARD
        .decode(compact)
        .map_err(|_| StoreError::InvalidRecord)
}

pub(crate) fn saved_commands(row: &CharacterRecord) -> Result<BTreeMap<i32, Vec<u8>>, StoreError> {
    // The original getter first checks the literal key before parsing;
    // an escaped-key old save is therefore not silently rewritten on a read.
    if !row.state_json.contains("\"skill_commands\"") {
        return Ok(BTreeMap::new());
    }
    row.state()?
        .get("skill_commands")
        .filter(|v| !v.is_null())
        .map(|v| {
            serde_json::from_value::<BTreeMap<i32, Option<String>>>(v.clone())
                .map_err(|_| StoreError::InvalidRecord)?
                .into_iter()
                .map(|(id, keys)| {
                    let keys = keys
                        .map(|encoded| decode_command_bytes(&encoded))
                        .transpose()?
                        .unwrap_or_default();
                    // Submitted entries are always nonempty. A typed null
                    // previous array cannot compare equal to any such entry;
                    // retaining its key with [] preserves that comparison.
                    Ok::<_, StoreError>((id, keys))
                })
                .collect()
        })
        .transpose()
        .map(|value| value.unwrap_or_default())
}

/// The original display getter reads Dictionary<int,byte[]> and then
/// looks up only currently learned (positive) skill ids. A valid legacy
/// non-positive key cannot contribute a displayed command. Keep the
/// existing command-replacement equality and physical path unchanged.
pub(crate) fn display_commands(
    row: &CharacterRecord,
) -> Result<BTreeMap<u32, Vec<u8>>, StoreError> {
    if !row.state_json.contains("\"skill_commands\"") {
        return Ok(BTreeMap::new());
    }
    let state = row.state()?;
    decode_display_commands(state.get("skill_commands"))
}

fn decode_display_commands(value: Option<&Value>) -> Result<BTreeMap<u32, Vec<u8>>, StoreError> {
    let Some(value) = value.filter(|value| !value.is_null()) else {
        return Ok(BTreeMap::new());
    };
    let stored = serde_json::from_value::<BTreeMap<i32, Option<String>>>(value.clone())
        .map_err(|_| StoreError::InvalidRecord)?;
    let mut visible = BTreeMap::new();
    for (id, encoded) in stored {
        let Some(encoded) = encoded else {
            // Dictionary<int,byte[]> accepts null. The original panel never
            // indexes a non-positive detached key, so that reference is unread.
            // A positive null retains the existing unsupported archive guard:
            // source foreach(null) can fail for a displayed learned skill.
            if id <= 0 {
                continue;
            }
            return Err(StoreError::InvalidRecord);
        };
        // The original typed dictionary parses every byte array, even when
        // the corresponding key cannot match any known learned skill.
        let keys = decode_command_bytes(&encoded)?;
        if id > 0 {
            visible.insert(id as u32, keys);
        }
    }
    Ok(visible)
}

fn commands(row: &CharacterRecord, body: &[u8]) -> Result<SkillEditPlan, StoreError> {
    let Some((&count, mut body)) = body.split_first() else {
        return Ok(failure(331));
    };
    let learned = learned_skills(row)?;
    let grow = normalized_grow(row)?;
    let catalog = NativeTpCatalog::pinned()?;
    let mut seen = BTreeSet::new();
    let mut changed = BTreeMap::new();
    for _ in 0..count {
        if body.len() < 3 {
            return Ok(failure(331));
        }
        let id = u16::from_le_bytes([body[0], body[1]]);
        let length = usize::from(body[2]);
        body = &body[3..];
        if id == 0 || !seen.insert(id) || length > body.len() {
            return Ok(failure(331));
        }
        let (keys, remaining) = body.split_at(length);
        body = remaining;
        if keys.is_empty() {
            continue;
        }
        // SkillBranches.Get returns a known class definition even at cap
        // zero (refunded/other branch). It rejects an invalid branch >5.
        let known = grow & 15 <= 5
            && (original_skill_source_metadata(row.job, id).is_ok()
                || catalog.knows(row.job, u32::from(id)));
        if !legal_command(keys)
            || !(known || learned.iter().any(|&(skill, _, _)| skill == u32::from(id)))
        {
            return Ok(failure(331));
        }
        // The Source compares the complete signed legacy dictionary before
        // replacing it. Detached negative/zero keys are not displayed, but
        // they still make a submitted positive map (or clear) a real edit.
        changed.insert(i32::from(id), keys.to_vec());
    }
    if !body.is_empty() {
        return Ok(failure(331));
    }
    if changed == saved_commands(row)? {
        return Ok(SkillEditPlan {
            next: None,
            ack: vec![1],
        });
    }
    let mut state = row.state()?;
    if changed.is_empty() {
        state
            .as_object_mut()
            .ok_or(StoreError::InvalidRecord)?
            .shift_remove("skill_commands");
    } else {
        let encoded: BTreeMap<_, _> = changed
            .into_iter()
            .map(|(id, keys)| (id, STANDARD.encode(keys)))
            .collect();
        state["skill_commands"] = json!(encoded);
    }
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(SkillEditPlan {
        next: Some(next),
        ack: vec![1],
    })
}

pub fn plan(
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    phase: &str,
    opcode: u16,
    body: &[u8],
) -> Result<SkillEditPlan, StoreError> {
    if !matches!(opcode, 28 | 331 | 778) {
        return Err(StoreError::InvalidRecord);
    }
    let Some(row) = row.filter(|row| account == Some(row.account_id.as_str())) else {
        return Ok(failure(opcode));
    };
    match opcode {
        28 => move_slot(row, body),
        331 if matches!(phase, "Town" | "Dungeon") => commands(row, body),
        331 => Ok(failure(331)),
        778 if phase == "Town" => crate::skill_sort::plan(row, body),
        778 => Ok(failure(778)),
        _ => unreachable!(),
    }
}

pub struct SkillEditResult {
    pub ack: Vec<u8>,
    pub saved: Option<PreparedSessionCommand>,
}

impl SkillEditResult {
    // One ACK is the sole source send boundary. Candidate SQL and the live
    // row/roster are published before attempting it; a transport failure
    // must not undo the committed edit or leave the session on the old row.
    pub fn publish(
        self,
        selected: &mut Option<CharacterRecord>,
        owner_snapshot: &mut Option<NativeAccountSnapshot>,
        roster: &mut [CharacterRecord],
        send: impl FnOnce(&[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        if let Some(saved) = self.saved {
            // Source C28 and ApplyTicketRow replace only this cached entry.
            // Other roles keep their own existing views until a roster reload.
            if let Some(cached) = roster.iter_mut().find(|row| row.id == saved.character.id) {
                *cached = saved.character.clone();
            }
            *selected = Some(saved.character);
            *owner_snapshot = Some(saved.snapshot);
        }
        send(&self.ack)
    }
}

pub fn execute(
    store: &NativeMysqlStore,
    row: Option<&CharacterRecord>,
    account: Option<&str>,
    phase: &str,
    opcode: u16,
    body: &[u8],
    now: i64,
) -> Result<SkillEditResult, StoreError> {
    execute_scoped(
        store,
        SkillEditScope {
            row,
            account,
            phase,
            opcode,
            body,
            now,
            selected_snapshot: None,
        },
    )
}

pub struct SkillEditScope<'a> {
    pub row: Option<&'a CharacterRecord>,
    pub account: Option<&'a str>,
    pub phase: &'a str,
    pub opcode: u16,
    pub body: &'a [u8],
    pub now: i64,
    /// Source Selected's own cached physical rows and hidden material view.
    /// Never substitute a newly fetched pool for a retired selected version.
    pub selected_snapshot: Option<&'a NativeAccountSnapshot>,
}

fn fixed_authority<'a>(
    snapshot: &'a NativeAccountSnapshot,
    owner: &str,
) -> Result<Option<&'a Value>, StoreError> {
    if snapshot.globals["AccountFixedMaterialBlocks"]
        .get(owner)
        .is_some()
    {
        return Ok(None);
    }
    let Some(pool) = snapshot.globals["AccountFixedMaterials"].get(owner) else {
        return Ok(None);
    };
    let revision = pool["Revision"]
        .as_i64()
        .filter(|v| *v >= 0)
        .ok_or(StoreError::InvalidRecord)?;
    let counts = pool["Counts"]
        .as_array()
        .filter(|v| v.len() == 12)
        .ok_or(StoreError::InvalidRecord)?;
    if pool["Version"].as_i64() != Some(1)
        || counts.iter().any(|v| {
            v.as_i64()
                .is_none_or(|n| !(0..=i64::from(i32::MAX)).contains(&n))
        })
    {
        return Err(StoreError::InvalidRecord);
    }
    Ok((revision != 0 || counts.iter().any(|v| v.as_i64() != Some(0))).then_some(pool))
}

pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: SkillEditScope<'_>,
) -> Result<SkillEditResult, StoreError> {
    use crate::selection_switch::{source_selected_physical, source_selected_runtime};
    let SkillEditScope {
        row,
        account,
        phase,
        opcode,
        body,
        now,
        selected_snapshot,
    } = scope;
    let logical = match (row, selected_snapshot) {
        (Some(row), Some(cached)) if cached.characters.iter().any(|r| r == row) => {
            Some(source_selected_runtime(cached, row)?)
        }
        (Some(row), _) => Some(row.clone()),
        (None, _) => None,
    };
    // Source C28 empty slots and C331 unchanged command map never enter
    // SaveRosterRow. Even a stale material token must not turn these into
    // persistence failures or refresh the old cached view.
    let plan = plan(logical.as_ref(), account, phase, opcode, body)?;
    let Some(next) = plan.next else {
        return Ok(SkillEditResult {
            ack: plan.ack,
            saved: None,
        });
    };
    let row = row.ok_or(StoreError::InvalidRecord)?;
    let logical = logical.as_ref().ok_or(StoreError::InvalidRecord)?;
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        let cached_authority = selected_snapshot
            .map(|cached| fixed_authority(cached, &row.account_id))
            .transpose()?
            .flatten();
        if fixed_authority(&snapshot, &row.account_id)? != cached_authority {
            return Err(StoreError::RevisionConflict);
        }
        let expected_physical = if let Some(cached) = selected_snapshot {
            source_selected_physical(cached, logical)?
        } else {
            row.clone()
        };
        let before = snapshot
            .characters
            .iter()
            .find(|physical| {
                // C28/778 CommitSkillPlan and C331 SaveSkillCommands share
                // Source CommitCharacterState's exact StateJson CAS. A name
                // metadata update alone leaves this cached Selected valid;
                // successful persistence writes its original header back.
                physical.id == expected_physical.id
                    && physical.account_id == expected_physical.account_id
                    && physical.state_json == expected_physical.state_json
            })
            .ok_or(StoreError::RevisionConflict)?;
        // Physical source rows must not carry transient account material
        // copies. Only strip the verified unchanged cached view.
        let next = source_selected_physical(&snapshot, &next)?;
        let next = commit_projection(&snapshot, before, &next, now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => Ok(SkillEditResult {
            ack: plan.ack,
            saved: Some(saved),
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(SkillEditResult {
                ack: failure(opcode).ack,
                saved: None,
            })
        }
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod display_command_getter_tests {
    use super::*;

    #[test]
    fn detached_signed_legacy_keys_do_not_mask_a_current_visible_command() {
        let raw = json!({"-7":"BA==","0":"BA==","5":"BA=="});
        let before = raw.clone();
        assert_eq!(
            decode_display_commands(Some(&raw)).unwrap(),
            BTreeMap::from([(5, vec![4])])
        );
        assert_eq!(raw, before);
        assert!(decode_display_commands(None).unwrap().is_empty());
        assert!(
            decode_display_commands(Some(&Value::Null))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn invalid_signed_key_or_invalid_byte_array_is_not_silently_ignored() {
        for raw in [
            json!({"2147483648":"BA=="}),
            json!({"-2147483649":"BA=="}),
            json!({"-7":"!","5":"BA=="}),
            json!({"5":"!"}),
        ] {
            assert!(decode_display_commands(Some(&raw)).is_err());
        }
    }

    #[test]
    fn null_nonpositive_legacy_values_do_not_create_a_visible_command() {
        let raw = json!({"-2147483648":null,"-7":null,"0":null,"5":"BA=="});
        let unchanged = raw.clone();
        assert_eq!(
            decode_display_commands(Some(&raw)).unwrap(),
            BTreeMap::from([(5, vec![4])])
        );
        assert_eq!(raw, unchanged);
        assert!(decode_display_commands(Some(&json!({"5":null}))).is_err());
        assert!(decode_display_commands(Some(&json!({"-7":null,"-8":"!"}))).is_err());
    }
}
