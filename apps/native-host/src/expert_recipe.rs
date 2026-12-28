//! Ordinary source recipe-item learning: authoritative profession, rank and
//! bag position, one material debit and one durable recipe record.
use crate::store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError};
use crate::town_entry::EntryPacket;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::OnceLock,
};
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "PascalCase")]
pub(crate) struct Formula {
    pub(crate) job: u8,
    pub(crate) rank: u8,
    pub(crate) product: i32,
    pub(crate) count: i32,
    pub(crate) inputs: Vec<i32>,
}
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Catalog {
    source_commit: String,
    known: BTreeSet<i64>,
    formulas: BTreeMap<i64, Formula>,
}
fn invalid() -> StoreError {
    StoreError::InvalidRecord
}
fn catalog() -> Result<&'static Catalog, StoreError> {
    static DATA: OnceLock<Result<Catalog, StoreError>> = OnceLock::new();
    DATA.get_or_init(|| {
        let catalog: Catalog = serde_json::from_slice(include_bytes!(
            "../resources/native-entry/expert-formulas.json"
        ))
        .map_err(|_| invalid())?;
        if catalog.source_commit != "68d38fbd5e2a26e6cbef6a500325a27299ddac1f"
            || catalog.known.len() != 159
            || catalog.formulas.len() != 139
            || catalog.formulas.iter().any(|(id, f)| {
                !catalog.known.contains(id)
                    || !matches!(f.job, 1 | 2 | 4)
                    || !(1..=11).contains(&f.rank)
                    || f.product <= 0
                    || f.count <= 0
                    || f.inputs.len() % 2 != 0
                    || f.inputs.chunks_exact(2).any(|x| x[0] < 0 || x[1] <= 0)
            })
        {
            return Err(invalid());
        }
        Ok(catalog)
    })
    .as_ref()
    .map_err(|e| *e)
}
pub(crate) fn formula(id: i64) -> Result<Option<&'static Formula>, StoreError> {
    Ok(catalog()?.formulas.get(&id))
}
#[cfg(test)]
pub(crate) fn metadata() -> Result<Value, StoreError> {
    serde_json::from_slice(include_bytes!(
        "../resources/native-entry/expert-formulas.json"
    ))
    .map_err(|_| invalid())
}
#[derive(Clone, Copy)]
pub(crate) struct Request {
    slot: u16,
    list: u8,
    instance: u32,
    code: u32,
    compact: bool,
}
pub(crate) fn parse(body: &[u8]) -> Option<Request> {
    let compact = body.len() == 10;
    let (list, at) = if compact {
        (0, 2)
    } else if body.len() >= 15 {
        (body[2], 3)
    } else {
        return None;
    };
    Some(Request {
        slot: u16::from_le_bytes([body[0], body[1]]),
        list,
        instance: u32::from_le_bytes(body[at..at + 4].try_into().ok()?),
        code: u32::from_le_bytes(body[at + 4..at + 8].try_into().ok()?),
        compact,
    })
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
fn allowed(state: &Value, slot: i32) -> bool {
    (3..=8).contains(&slot) || (65..=96 + crate::tutorial_flags::expansion(state)).contains(&slot)
}
pub(crate) struct Outcome {
    pub(crate) prepared: Option<PreparedSessionCommand>,
    pub(crate) packets: Vec<EntryPacket>,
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
    r: Request,
    c: Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let catalog = catalog()?;
    let is_code = catalog.known.contains(&i64::from(r.code));
    let slot = i32::from(r.slot);
    let is_actual = selected
        .map(|row| {
            row.state().map(|s| {
                crate::tutorial_flags::inventory(&s, c.now)
                    .iter()
                    .any(|i| i.0 == slot && catalog.known.contains(&i.1))
            })
        })
        .transpose()?
        .unwrap_or(false);
    if !is_code && !is_actual {
        return Ok(None);
    }
    let deny = || {
        let mut body = vec![0, 20, 0, r.list];
        body.extend(r.instance.to_le_bytes());
        body.extend(r.code.to_le_bytes());
        Some(Outcome {
            prepared: None,
            packets: vec![packet(1, 44, body)],
        })
    };
    let Some(selected) = selected
        .filter(|_| c.current && c.phase == "Town" && r.list == 0 && (!r.compact || r.code != 0))
    else {
        return Ok(deny());
    };
    let snapshot = store.account_snapshot(&selected.account_id)?;
    let Some(physical) = snapshot.characters.iter().find(|row| row.id == selected.id) else {
        return Ok(deny());
    };
    let row = if selected.state_json == physical.state_json {
        crate::selection_switch::source_selected_runtime(&snapshot, selected)?
    } else {
        selected.clone()
    };
    if crate::selection_switch::source_selected_physical(&snapshot, &row)
        .ok()
        .as_ref()
        != Some(physical)
        || crate::selection_session::fixed_view_revision(&snapshot, &selected.account_id)?
            != c.fixed_revision
    {
        return Ok(deny());
    }
    let mut state = row.state()?;
    let prior = state.clone();
    let mut bag = crate::tutorial_flags::inventory(&state, c.now);
    if !allowed(&state, slot)
        || crate::tutorial_flags::locked(&state, slot)
        || bag.iter().filter(|entry| entry.0 == slot).count() != 1
    {
        return Ok(deny());
    }
    let Some(at) = bag
        .iter()
        .position(|i| i.0 == slot && i.2 > 0 && (r.code == 0 || i.1 == i64::from(r.code)))
    else {
        return Ok(deny());
    };
    let original = bag[at];
    let Some(formula) = catalog.formulas.get(&original.1) else {
        return Ok(deny());
    };
    let Some(job) = state.get_mut("expert_job").filter(|v| v.is_object()) else {
        return Ok(deny());
    };
    if job["id"].as_i64() != Some(i64::from(formula.job))
        || job["level"]
            .as_i64()
            .is_none_or(|n| n < i64::from(formula.rank))
    {
        return Ok(deny());
    }
    let Some(learned) = job["recipes"].as_array_mut() else {
        return Ok(deny());
    };
    if learned.len() >= 255
        || learned
            .iter()
            .any(|id| id.as_i64().is_none_or(|id| id == original.1))
    {
        return Ok(deny());
    }
    learned.push(serde_json::json!(original.1));
    if original.2 == 1 {
        bag.remove(at);
        if !crate::tutorial_flags::clear_position(&mut state, &prior, slot, false, c.now) {
            return Ok(deny());
        }
    } else {
        bag[at].2 -= 1;
    }
    let Some(next) =
        crate::tutorial_flags::write_received_untimed(&row, state, &bag, c.now, |_| None)?
    else {
        return Ok(deny());
    };
    let next =
        crate::selection_switch::source_selected_physical(&snapshot, &next).and_then(|next| {
            crate::selection_switch::commit_projection(&snapshot, physical, &next, c.now)
        })?;
    let saved = match store.save_native_character_no_cera_delta_stage(&snapshot, &next) {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(deny());
        }
        Err(e) => return Err(e),
    };
    let runtime = crate::inventory::runtime_row(&saved.snapshot, &saved.character, c.now)?;
    let after = runtime.state()?;
    let mut ack = vec![1];
    ack.extend(r.slot.to_le_bytes());
    ack.push(0);
    ack.extend(r.instance.to_le_bytes());
    ack.extend((original.1 as u32).to_le_bytes());
    let remaining = original.2 - 1;
    let item = if remaining > 0 {
        original.1
    } else {
        i64::from(u32::MAX)
    };
    let body = crate::ordinary3_pickup::item_update(&after, slot, item, remaining, 0)?;
    let progress = crate::quest_progress::NativeQuestProgressView::new(
        &runtime,
        crate::quests::NativeQuestCatalog::pinned()?,
        crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
        c.now,
    )?;
    let packets = vec![
        packet(1, 44, ack),
        packet(0, 14, body),
        packet(0, 205, crate::expert_machine::details(&after)?),
        packet(0, 561, progress.active561()?),
    ];
    Ok(Some(Outcome {
        prepared: Some(saved),
        packets,
    }))
}
