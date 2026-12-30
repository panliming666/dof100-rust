use super::{Context, Plan, plan, rule};
use crate::{
    entry_actor::ActorContext,
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, PreparedSessionCommand,
        StoreError,
    },
    town_entry::EntryPacket,
};
use dof100_domain::native_awakening_source_metadata::raw_awakening_profile;

struct Request {
    opcode: u16,
    slot: u16,
    action: u32,
    shape: bool,
    body: Vec<u8>,
}
impl Request {
    fn read(opcode: u16, body: &[u8]) -> Option<Self> {
        let slot = u16::from_le_bytes(body.get(..2)?.try_into().ok()?);
        if opcode == 507 {
            let action = u32::from_le_bytes(body.get(7..11)?.try_into().ok()?);
            if !matches!(action, 119 | 122 | 130) {
                return None;
            }
            return Some(Self {
                opcode,
                slot,
                action,
                shape: body.len() == 19 && body[2..7] == [0; 5] && body[11..19] == [0; 8],
                body: body.to_vec(),
            });
        }
        (opcode == 44).then(|| Self {
            opcode,
            slot,
            action: 0,
            shape: false,
            body: body.to_vec(),
        })
    }
    fn rejected(&self) -> EntryPacket {
        let body = if self.opcode == 44 {
            crate::pet_rename::item_use_rejection(&self.body)
        } else {
            let mut body = vec![0, 19, 0];
            body.extend(self.slot.to_le_bytes());
            body.push(0);
            body.extend(self.action.to_le_bytes());
            body
        };
        packet(1, self.opcode, body)
    }
}
fn packet(class: u8, opcode: u16, body: Vec<u8>) -> EntryPacket {
    EntryPacket {
        class,
        opcode,
        body,
        compressed: false,
    }
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub selected: Option<CharacterRecord>,
    pub used: bool,
    request: Request,
    plan: Option<Plan>,
    silent: bool,
}
fn rejected(request: Request, silent: bool) -> Outcome {
    Outcome {
        prepared: None,
        selected: None,
        used: false,
        request,
        plan: None,
        silent,
    }
}

/// Original C507 uses its fresh row. C44 and action130 explicitly reject
/// awakening tickets without consuming them or changing session authority.
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    opcode: u16,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Option<Outcome>, StoreError> {
    let Some(request) = Request::read(opcode, body) else {
        return Ok(None);
    };
    let now = context.now_millis.div_euclid(1000);
    if opcode == 44 || request.action == 130 {
        let held = selected
            .map(|row| row.state())
            .transpose()?
            .and_then(|state| {
                crate::period_inventory::effective_inventory(&state, now)
                    .into_iter()
                    .find(|item| item.0 == i32::from(request.slot))
                    .map(|item| item.1)
            });
        if held.map(rule).transpose()?.flatten().is_none() {
            return Ok(None);
        }
        let silent = opcode == 507 && (!context.current_owner || !request.shape);
        return Ok(Some(rejected(request, silent)));
    }
    if !context.current_owner || selected.is_none() || !request.shape {
        return Ok(Some(rejected(request, true)));
    }
    if context.phase != "Town" {
        return Ok(Some(rejected(request, false)));
    }
    let selected = selected.unwrap();
    let snapshot = match store.account_snapshot(&selected.account_id) {
        Ok(snapshot) => snapshot,
        Err(StoreError::Unavailable | StoreError::RevisionConflict) => {
            return Ok(Some(rejected(request, false)));
        }
        Err(error) => return Err(error),
    };
    let Some(physical) = snapshot
        .characters
        .iter()
        .find(|row| row.id == selected.id && row.account_id == selected.account_id)
    else {
        return Ok(Some(rejected(request, true)));
    };
    let row = crate::selection_switch::source_selected_runtime(&snapshot, physical)?;
    let inventory = crate::period_inventory::effective_inventory(&row.state()?, now);
    let Some(held) = inventory
        .iter()
        .find(|item| item.0 == i32::from(request.slot))
    else {
        return Ok(Some(rejected(request, false)));
    };
    if inventory
        .iter()
        .filter(|item| item.0 == i32::from(request.slot))
        .count()
        != 1
    {
        return Ok(Some(rejected(request, false)));
    }
    let Some(rule) = rule(held.1)? else {
        return Ok(Some(rejected(request, false)));
    };
    if let Some(product) = rule.adventure.as_ref()
        && (held.2 != 1
            || !crate::growth_equip_ticket::adventure_usable(
                &row,
                i32::from(request.slot),
                product,
                now,
            )?)
    {
        return Ok(Some(rejected(request, false)));
    }
    let stage = if request.action == 119 { 1 } else { 2 };
    let grow = crate::completion_projection::grow(&row)?;
    let profile = raw_awakening_profile(row.job, grow & 15, stage).ok();
    if rule.stage != stage
        || profile.is_none_or(|profile| profile.quests.is_empty())
        || context
            .last_use_millis
            .is_some_and(|last| i128::from(context.now_millis) - i128::from(last) < 1000)
    {
        return Ok(Some(rejected(request, false)));
    }
    let Some(plan) = plan(&row, i32::from(request.slot), held.1, now)? else {
        return Ok(Some(rejected(request, false)));
    };
    let globals = crate::growth_equip_ticket::pass::stage(
        &snapshot.globals,
        &row.account_id,
        plan.newly_completed,
        context.battle_pass_open,
        now,
    )?;
    let saved = (|| {
        let mut next =
            crate::selection_switch::source_selected_physical(&snapshot, &plan.character)?;
        next = crate::selection_switch::commit_projection(&snapshot, physical, &next, now)?;
        next.state_json = crate::source_state_json::state(&next.state()?)?;
        store.save_native_world_no_cera_delta_stage(&snapshot, &next, &globals, true)
    })();
    let prepared = match saved {
        Ok(saved) => saved,
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            return Ok(Some(rejected(request, false)));
        }
        Err(error) => return Err(error),
    };
    let adopted =
        crate::selection_switch::source_selected_runtime(&prepared.snapshot, &prepared.character)?;
    Ok(Some(Outcome {
        prepared: Some(prepared),
        selected: Some(adopted),
        used: true,
        request,
        plan: Some(plan),
        silent: false,
    }))
}

pub fn publish<'a>(
    outcome: Outcome,
    actor: impl FnMut(
        &NativeAccountSnapshot,
        &CharacterRecord,
        i64,
    ) -> Result<ActorContext<'a>, StoreError>,
    environment: &crate::quests::QuestEnvironment<'_>,
    clock: impl FnMut() -> Result<i64, StoreError>,
    mut send: impl FnMut(EntryPacket) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    let Some(plan) = outcome.plan else {
        if !outcome.silent {
            send(outcome.request.rejected())?;
        }
        return Ok(false);
    };
    let row = outcome.selected.as_ref().ok_or(StoreError::InvalidRecord)?;
    let snapshot = &outcome
        .prepared
        .as_ref()
        .ok_or(StoreError::InvalidRecord)?
        .snapshot;
    let mut body = vec![1];
    body.extend(outcome.request.slot.to_le_bytes());
    body.push(0);
    body.extend(outcome.request.action.to_le_bytes());
    send(packet(1, 507, body))?;
    let mut state = row.state()?;
    if let Some(state) = state.as_object_mut() {
        state.shift_remove("unsealed");
        state.shift_remove("durability");
    }
    send(packet(
        0,
        14,
        crate::ordinary3_pickup::item_update(
            &state,
            i32::from(outcome.request.slot),
            if plan.remaining > 0 {
                plan.rule.item
            } else {
                i64::from(u32::MAX)
            },
            plan.remaining,
            0,
        )?,
    ))?;
    crate::growth_equip_ticket::publish_projection(
        snapshot,
        row,
        &plan.route,
        actor,
        environment,
        clock,
        send,
    )
}
