use super::*;
use crate::store::NativeMysqlStore;
pub fn recognizes(row: &CharacterRecord, body: &[u8]) -> Result<bool, StoreError> {
    if body.len() < 2 {
        return Ok(false);
    }
    let slot = i64::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
    let state = row.state()?;
    let held = state
        .get("inventory")
        .and_then(serde_json::Value::as_array)
        .and_then(|items| {
            items.iter().find(|item| {
                item.as_array()
                    .is_some_and(|item| item.len() >= 3 && item[0].as_i64() == Some(slot))
            })
        })
        .and_then(|item| item[1].as_i64());
    if let Some(item) = held {
        return Ok(parent(item));
    }
    Ok(body.len() == 14
        && product(i64::from(u32::from_le_bytes(
            body[8..12].try_into().unwrap(),
        ))))
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
) -> Result<Option<Outcome>, StoreError> {
    if !matches!(context.opcode, 160 | 510) {
        return Ok(None);
    }
    let Some(selected) = selected else {
        return Ok((body.len() == 14
            && product(i64::from(u32::from_le_bytes(
                body[8..12].try_into().unwrap(),
            ))))
        .then(|| crate::dark_remodel::rejected(context.opcode)));
    };
    if !recognizes(selected, body)? {
        return Ok(None);
    }
    if !context.current_owner {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    }
    let plan = match plan(selected, body, context.opcode, context.now) {
        Ok(Some(plan)) => plan,
        Ok(None) | Err(StoreError::InvalidRecord) => {
            return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
        }
        Err(error) => return Err(error),
    };
    let before = crate::tutorial_flags::inventory(&selected.state()?, context.now);
    let Some(candidate) = received_candidate(selected, &plan, context.now)? else {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    };
    crate::dark_remodel::commit_received(
        store,
        selected,
        plan,
        candidate,
        before,
        &crate::dark_remodel::Context {
            opcode: context.opcode,
            current_owner: context.current_owner,
            phase: "",
            now: context.now,
            tick: 0,
            ready_at: None,
            fixed_revision: context.fixed_revision,
        },
    )
    .map(Some)
}
