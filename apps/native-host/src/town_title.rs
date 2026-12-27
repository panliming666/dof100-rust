//! Original TitleBook.RecordTownStay and its independent publication suffix.
use crate::{
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};
use serde_json::{Value, json};
use std::io;

pub enum Outcome {
    Already,
    Deferred,
    Saved(Box<PreparedSessionCommand>),
}

/// Only the actual connected Town owner may call this after the source
/// monotonic threshold. Persist exactly the objective, never the elapsed time.
pub fn record(
    store: &NativeMysqlStore,
    row: &CharacterRecord,
    now: i64,
) -> Result<Outcome, StoreError> {
    if row.level < 10 {
        return Ok(Outcome::Deferred);
    }
    let mut state = row.state()?;
    if state["completed_quests"]
        .as_array()
        .is_some_and(|done| done.iter().any(|id| id.as_u64() == Some(6595)))
        || state["title_actions"]["6595"]
            .as_i64()
            .and_then(|n| i32::try_from(n).ok())
            .is_some_and(|n| n >= 1)
    {
        return Ok(Outcome::Already);
    }
    if state.get("title_actions").is_none_or(Value::is_null) {
        state["title_actions"] = json!({});
    }
    let Some(actions) = state["title_actions"].as_object_mut() else {
        return Ok(Outcome::Deferred);
    };
    actions.insert("6595".to_owned(), json!(1));
    let save = (|| {
        let snapshot = store.account_snapshot(&row.account_id)?;
        if !snapshot.characters.iter().any(|r| r == row) {
            return Err(StoreError::RevisionConflict);
        }
        let mut next = row.clone();
        next.state_json = state.to_string();
        let next = crate::selection_switch::commit_projection(&snapshot, row, &next, now)?;
        store.save_native_character_no_cera_delta_stage(&snapshot, &next)
    })();
    Ok(match save {
        Ok(saved) => Outcome::Saved(Box::new(saved)),
        Err(_) => Outcome::Deferred,
    })
}

/// Prepare the exact direct publications. The session adopts the durable
/// saved row before invoking the sequential sender.
pub fn notifications(
    saved: &PreparedSessionCommand,
    now: i64,
) -> Result<Vec<EntryPacket>, StoreError> {
    let mut packets = Vec::new();
    if saved.character.state()?["accepted_quests"]
        .as_array()
        .is_some_and(|list| list.iter().any(|id| id.as_u64() == Some(6595)))
    {
        let catalog = crate::quests::NativeQuestCatalog::pinned()?;
        let view_row = crate::inventory::runtime_row(&saved.snapshot, &saved.character, now)?;
        let progress = crate::quest_progress::NativeQuestProgressView::new(
            &view_row,
            catalog,
            crate::quest_progress::NativeQuestProgressCatalog::pinned()?,
            now,
        )?;
        packets.push(EntryPacket {
            class: 0,
            opcode: 561,
            body: progress.active561()?,
            compressed: false,
        });
    }
    packets.push(EntryPacket {
        class: 0,
        opcode: 488,
        body: crate::town_entry::activity_body(
            "已在城镇连续停留 5 小时，可在称号簿领取对应称号。",
            false,
        )?,
        compressed: false,
    });
    Ok(packets)
}

/// Direct source sends stop at the first failure; callers have already
/// committed and adopted the physical record. No compensation or resend.
pub fn publish(
    packets: &[EntryPacket],
    mut send: impl FnMut(&EntryPacket) -> io::Result<()>,
) -> io::Result<()> {
    for packet in packets {
        send(packet)?;
    }
    Ok(())
}
