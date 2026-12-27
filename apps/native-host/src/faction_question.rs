//! Original C33 alliance questionnaire (3868/3869) at the real NPC scene.
//! This stores the answer/readiness only. C34 rewards and other story routes
//! have separate original contracts and are never synthesized here.
use crate::{
    quest_progress::{NativeQuestProgressCatalog, NativeQuestProgressView},
    quests::NativeQuestCatalog,
    selection_session::{RequestedRoster, fixed_view_revision},
    selection_switch::{commit_projection, source_selected_physical, source_selected_runtime},
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
pub struct Scope<'a> {
    pub selected: Option<&'a CharacterRecord>,
    pub authority: Option<&'a RequestedRoster>,
    pub account: Option<&'a str>,
    pub current: bool,
    pub phase: &'a str,
    pub town: u32,
    pub area: u32,
    pub now: i64,
    pub body: &'a [u8],
}
pub struct ResultPlan {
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
fn reject() -> ResultPlan {
    ResultPlan {
        saved: None,
        packets: vec![packet(1, 33, vec![0, 7, 0])],
    }
}
pub fn question(body: &[u8]) -> Option<u32> {
    let id = u16::from_le_bytes(body.get(2..4)?.try_into().ok()?) as u32;
    matches!(id, 3868 | 3869).then_some(id)
}
fn valid_answer(id: u32, answer: u64) -> bool {
    matches!((id, answer), (3868, 0..=2) | (3869, 0..=1))
}
fn prior(state: &Value, id: u32) -> Result<Option<u64>, StoreError> {
    let Some(answers) = state
        .get("faction_question_answers")
        .filter(|v| !v.is_null())
    else {
        return Ok(None);
    };
    let map = answers.as_object().ok_or(StoreError::InvalidRecord)?;
    let Some(value) = map.get(&id.to_string()) else {
        return Ok(None);
    };
    let answer = value
        .as_u64()
        .filter(|a| valid_answer(id, *a))
        .ok_or(StoreError::InvalidRecord)?;
    Ok(Some(answer))
}
enum Plan {
    Reject,
    Same,
    Save(CharacterRecord),
}
fn plan(row: &CharacterRecord, id: u32, answer: u8) -> Result<Plan, StoreError> {
    if !valid_answer(id, u64::from(answer)) {
        return Ok(Plan::Reject);
    }
    let mut state = row.state()?;
    let old = match prior(&state, id) {
        Ok(p) => p,
        Err(StoreError::InvalidRecord) => return Ok(Plan::Reject),
        Err(e) => return Err(e),
    };
    let quests = NativeQuestCatalog::pinned()?;
    let accepted = crate::quests::accepted_ids(&state)?;
    let done = crate::quests::ids(&state, "completed_quests")?;
    let effective = quests.effective_completed(row)?.into_iter().collect();
    let eligible = quests.character_eligible_state(row, &state, id, &accepted, &effective)?;
    if done.contains(&id) {
        return Ok(if old == Some(u64::from(answer)) && eligible {
            Plan::Same
        } else {
            Plan::Reject
        });
    }
    let other = if id == 3868 { 3869 } else { 3868 };
    let choice = match state.get("faction_choice") {
        None | Some(Value::Null) => 0,
        Some(value) => match value.as_u64().and_then(|v| u32::try_from(v).ok()) {
            Some(n) => n,
            None => return Ok(Plan::Reject),
        },
    };
    if row.level < 85
        || !eligible
        || !quests.requirements_state(id, &effective)
        || !accepted.contains(&id)
        || (3870..=3874).contains(&choice)
        || accepted
            .iter()
            .chain(&done)
            .any(|q| (3870..=3874).contains(q) || *q == other)
    {
        return Ok(Plan::Reject);
    }
    let key = id.to_string();
    if let Some(previous) = old {
        let ready = state
            .get("wisdom_map_ready")
            .and_then(|v| v.get(&key))
            .and_then(Value::as_bool)
            == Some(true);
        return Ok(if previous == u64::from(answer) && ready {
            Plan::Same
        } else {
            Plan::Reject
        });
    }
    for field in ["faction_question_answers", "wisdom_map_ready"] {
        if state.get(field).is_none_or(Value::is_null) {
            state[field] = json!({});
        }
        if !state[field].is_object() {
            return Ok(Plan::Reject);
        }
    }
    state["faction_question_answers"][&key] = json!(answer);
    state["wisdom_map_ready"][&key] = json!(true);
    let mut next = row.clone();
    next.state_json = state.to_string();
    Ok(Plan::Save(next))
}
fn success(row: &CharacterRecord, id: u32, now: i64) -> Result<Vec<EntryPacket>, StoreError> {
    let mut ack = vec![1];
    ack.extend((id as u16).to_le_bytes());
    ack.extend(0u32.to_le_bytes());
    let quests = NativeQuestCatalog::pinned()?;
    let body =
        NativeQuestProgressView::new(row, quests, NativeQuestProgressCatalog::pinned()?, now)?
            .active561()?;
    let empty = body == [0, 0, 0, 0];
    let mut packets = vec![packet(1, 33, ack), packet(0, 561, body)];
    if empty {
        packets.push(EntryPacket {
            class: 0,
            opcode: 342,
            body: quests.completed342_body(row)?,
            compressed: true,
        });
    }
    Ok(packets)
}
pub fn execute(store: &NativeMysqlStore, scope: Scope<'_>) -> Result<ResultPlan, StoreError> {
    let Some(id) = question(scope.body) else {
        return Ok(ResultPlan {
            saved: None,
            packets: vec![],
        });
    };
    if !matches!(scope.body.len(), 6 | 7) || scope.body[..2] != [33, 0] {
        return Ok(ResultPlan {
            saved: None,
            packets: vec![],
        });
    }
    if scope.body.len() != 6
        || scope.body[4] != 0
        || !scope.current
        || scope.phase != "Town"
        || scope.town != 22
        || scope.area != 3
    {
        return Ok(reject());
    }
    let Some(row) = scope
        .selected
        .filter(|r| scope.account == Some(r.account_id.as_str()))
    else {
        return Ok(reject());
    };
    let logical = scope.authority.map_or(row, |a| &a.row);
    // No event-specific rows are admitted to the ordinary questionnaire.
    if logical
        .state()?
        .get("blade_song")
        .is_some_and(Value::is_object)
    {
        return Ok(reject());
    }
    let next = match plan(logical, id, scope.body[5])? {
        Plan::Reject => return Ok(reject()),
        Plan::Same => {
            return Ok(ResultPlan {
                saved: None,
                packets: success(logical, id, scope.now)?,
            });
        }
        Plan::Save(next) => next,
    };
    let attempt = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        let before = snapshot
            .characters
            .iter()
            .find(|r| r.id == row.id)
            .ok_or(StoreError::RevisionConflict)?;
        if fixed_view_revision(&snapshot, &row.account_id)?
            != scope.authority.and_then(|a| a.fixed_revision)
            || source_selected_physical(&snapshot, logical)? != *before
            || (row != before && source_selected_physical(&snapshot, row)? != *before)
        {
            return Err(StoreError::RevisionConflict);
        }
        let next = commit_projection(
            &snapshot,
            before,
            &source_selected_physical(&snapshot, &next)?,
            scope.now,
        )?;
        let mut candidate: NativeAccountSnapshot = snapshot.clone();
        *candidate
            .characters
            .iter_mut()
            .find(|r| r.id == row.id)
            .ok_or(StoreError::RevisionConflict)? = next.clone();
        success(&source_selected_runtime(&candidate, &next)?, id, scope.now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    match attempt {
        Ok(saved) => Ok(ResultPlan {
            packets: success(
                &source_selected_runtime(&saved.snapshot, &saved.character)?,
                id,
                scope.now,
            )?,
            saved: Some(saved),
        }),
        Err(StoreError::RevisionConflict | StoreError::Unavailable | StoreError::InvalidRecord) => {
            Ok(reject())
        }
        Err(e) => Err(e),
    }
}

/// Original direct writer: a failure in ACK/active/empty-completed prefix
/// stops publication; committed answer or old read-only state is retained.
pub(crate) fn publish(
    packets: Vec<EntryPacket>,
    mut send: impl FnMut(&EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in &packets {
        send(packet)?;
    }
    Ok(())
}
