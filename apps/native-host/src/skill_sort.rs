//! C778 in C# dev c1a8d2: a permutation of the current fourteen hotkeys.
//! A rejected town request still refreshes N19, after its failure ACK. A
//! no-op never enters CommitSkillPlan and retains the raw persisted JSON.
use crate::{
    skill_edit::{SkillEditPlan, SkillEditResult, SkillEditScope},
    skill_training::TrainingPublication,
    skills::{NativeTpCatalog, learned_skills},
    store::{CharacterRecord, NativeMysqlStore, StoreError},
};
use serde_json::{Value, json};
use std::collections::BTreeSet;

type Skill = (u32, u32, u32);

/// Match SortedHotkeys without changing ranks, passive/list slots or the
/// original dictionary order. Legacy duplicate slots are resolved by the
/// complete requested skill-ID permutation, rather than by choosing a winner.
pub fn sorted_hotkeys(current: &[Skill], body: &[u8]) -> Option<Vec<Skill>> {
    if body.len() != 28 {
        return None;
    }
    let mut pending = current
        .iter()
        .filter(|skill| skill.2 < 14)
        .map(|skill| skill.0)
        .collect::<BTreeSet<_>>();
    if pending.is_empty() {
        return None;
    }
    let mut next = current.to_vec();
    for (slot, bytes) in body.chunks_exact(2).enumerate() {
        let id = u16::from_le_bytes([bytes[0], bytes[1]]);
        if id == u16::MAX {
            continue;
        }
        let id = u32::from(id);
        if !pending.remove(&id) {
            return None;
        }
        next.iter_mut().find(|skill| skill.0 == id)?.2 = slot as u32;
    }
    pending.is_empty().then_some(next)
}

pub(crate) fn plan(row: &CharacterRecord, body: &[u8]) -> Result<SkillEditPlan, StoreError> {
    let current = learned_skills(row)?;
    let Some(mut sorted) = sorted_hotkeys(&current, body) else {
        return Ok(SkillEditPlan {
            next: None,
            ack: vec![0, 20, 0],
        });
    };
    if sorted == current {
        return Ok(SkillEditPlan {
            next: None,
            ack: vec![1],
        });
    }
    // Source checks this only when it actually invokes CommitSkillPlan.
    if sorted.len() > usize::from(u8::MAX) {
        return Ok(SkillEditPlan {
            next: None,
            ack: vec![0, 20, 0],
        });
    }
    sorted.sort_by_key(|skill| skill.0);
    let mut state = row.state()?;
    let spent = state
        .get("sp_spent")
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .max(0);
    state["skills"] = json!(sorted);
    state["sp_spent"] = json!(spent);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(SkillEditPlan {
        next: Some(next),
        ack: vec![1],
    })
}

pub struct SkillSortResult {
    pub edit: SkillEditResult,
    pub synchronize: bool,
}

/// The caller supplies the actual CurrentPlayer ownership result. This flag
/// never grants ownership or changes the source's Town-only admission.
pub fn execute_scoped(
    store: &NativeMysqlStore,
    scope: SkillEditScope<'_>,
    current_owner: bool,
) -> Result<SkillSortResult, StoreError> {
    if scope.opcode != 778 {
        return Err(StoreError::InvalidRecord);
    }
    let synchronize = current_owner
        && scope.phase == "Town"
        && scope
            .row
            .is_some_and(|row| scope.account == Some(row.account_id.as_str()));
    if !synchronize {
        return Ok(SkillSortResult {
            edit: SkillEditResult {
                ack: vec![0, 20, 0],
                saved: None,
            },
            synchronize: false,
        });
    }
    Ok(SkillSortResult {
        edit: crate::skill_edit::execute_scoped(store, scope)?,
        synchronize,
    })
}

impl SkillSortResult {
    /// Adopt a successful commit before ACK. Only after that actual publish
    /// boundary, render the currently selected N19, including rejection paths.
    pub fn publish(
        self,
        publication: TrainingPublication<'_>,
        mut send: impl FnMut(u8, u16, &[u8]) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let TrainingPublication {
            store,
            selected,
            owner_snapshot,
            roster,
            account,
            now,
        } = publication;
        let applied = self.edit.ack == [1];
        if let Some(saved) = self.edit.saved {
            *selected = Some(saved.character);
            *owner_snapshot = Some(saved.snapshot);
        }
        // ApplyTicketRow updates only the matching cached roster entry, even
        // for a successful no-op. Other characters keep their cached versions.
        if applied
            && let Some(row) = selected.as_ref()
            && let Some(cached) = roster.iter_mut().find(|cached| cached.id == row.id)
        {
            *cached = row.clone();
        }
        send(1, 778, &self.edit.ack)?;
        if self.synchronize
            && let Some(row) = selected
                .as_ref()
                .filter(|row| account == Some(row.account_id.as_str()))
        {
            let snapshot = store
                .account_snapshot(&row.account_id)
                .map_err(std::io::Error::other)?;
            let premium =
                crate::premium_state::PremiumView::read(&snapshot.globals, &row.account_id)
                    .map_err(std::io::Error::other)?;
            let body = crate::skills::skill19_body(
                row,
                NativeTpCatalog::pinned().map_err(std::io::Error::other)?,
                premium.skill_contract(now),
            )
            .map_err(std::io::Error::other)?;
            send(0, 19, &body)?;
        }
        Ok(())
    }
}
