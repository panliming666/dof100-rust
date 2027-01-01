use super::*;
use crate::store::NativeMysqlStore;
pub struct Context {
    pub opcode: u16,
    pub current_owner: bool,
    pub now: i64,
    pub fixed_revision: Option<i64>,
}
pub fn recognizes(row: &CharacterRecord, body: &[u8], opcode: u16) -> Result<bool, StoreError> {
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
    // The two leaf rewards have no gift definitions. A repeated C160 at the
    // spent parent slot is the original failure, even when a reward reused it.
    Ok(held.is_some_and(crate::starter86::is_box)
        || held == Some(8111)
        || opcode == 160
            && matches!(body.len(), 6 | 8)
            && held.is_none_or(|item| matches!(item, 8107 | 8108)))
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
) -> Result<Option<Outcome>, StoreError> {
    execute_with_random(store, selected, body, context, &mut TrustedLootRandom)
}
/// A trusted host may replay legal ticket representatives for observed source
/// outcomes. This is never a native client request field or a final-state patch.
pub fn execute_observed(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
    tickets: &[i64],
) -> Result<Option<Outcome>, StoreError> {
    struct Observed<'a>(std::slice::Iter<'a, i64>);
    impl LootRandom for Observed<'_> {
        fn draw(&mut self, kind: DrawKind, min: i64, max: i64) -> Result<i64, StoreError> {
            if kind != DrawKind::NextMax || min != 0 || max != 2000 {
                return Err(StoreError::InvalidRecord);
            }
            self.0
                .next()
                .copied()
                .filter(|value| (min..max).contains(value))
                .ok_or(StoreError::InvalidRecord)
        }
    }
    execute_with_random(
        store,
        selected,
        body,
        context,
        &mut Observed(tickets.iter()),
    )
}
pub fn execute_with_random(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context,
    random: &mut impl LootRandom,
) -> Result<Option<Outcome>, StoreError> {
    if !matches!(context.opcode, 160 | 510) {
        return Ok(None);
    }
    let Some(selected) = selected else {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    };
    if !recognizes(selected, body, context.opcode)? {
        return Ok(None);
    }
    if !context.current_owner {
        return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
    }
    // Only the original Build exception boundary converts invalid plans to
    // ACK failure. Preview/receipt errors at CommitGift remain outside it.
    if crate::starter86::enabled() && body.len() >= 2 {
        let slot = i32::from(u16::from_le_bytes(body[..2].try_into().unwrap()));
        let before = crate::tutorial_flags::inventory(&selected.state()?, context.now);
        if before
            .iter()
            .any(|i| i.0 == slot && crate::starter86::is_box(i.1))
        {
            let Some((plan, candidate)) =
                crate::starter86::gift(selected, body, context.opcode, context.now)?
            else {
                return Ok(Some(crate::dark_remodel::rejected(context.opcode)));
            };
            return crate::dark_remodel::commit_received(
                store,
                selected,
                plan,
                candidate,
                before,
                &crate::dark_remodel::Context {
                    opcode: context.opcode,
                    current_owner: context.current_owner,
                    phase: "Town",
                    now: context.now,
                    tick: 0,
                    ready_at: None,
                    fixed_revision: context.fixed_revision,
                },
            )
            .map(Some);
        }
    }
    let plan = match plan_with_random(selected, body, context.opcode, context.now, random) {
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
