//! C1787 keeps its one asset/account save before the ACK. Packet builders are
//! deliberately lazy: a later read/send fault retains the committed prefix.
use super::{Mode, UpgradePlan, plan};
use crate::{
    ordinary3_combat::{DrawKind, LootRandom, TrustedLootRandom},
    store::{CharacterRecord, NativeMysqlStore, PreparedSessionCommand, StoreError},
    town_entry::EntryPacket,
};

pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub special_run_kind: u32,
    pub special_run_party: u32,
    pub raid_channel: bool,
    pub now: i64,
    /// Retained Selected authority. Never refresh a stale token on rejection.
    pub fixed_revision: Option<i64>,
}
pub struct Outcome {
    pub prepared: Option<PreparedSessionCommand>,
    pub result: Option<UpgradePlan>,
}
fn rejected() -> Outcome {
    Outcome {
        prepared: None,
        result: None,
    }
}
pub fn execute(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
) -> Result<Outcome, StoreError> {
    execute_with_random(store, selected, body, context, &mut TrustedLootRandom)
}
/// Host-owned observations are available to isolated parity tests. The real
/// network entry calls execute, which owns its cryptographic random source.
pub fn execute_with_random(
    store: &NativeMysqlStore,
    selected: Option<&CharacterRecord>,
    body: &[u8],
    context: &Context<'_>,
    random: &mut dyn LootRandom,
) -> Result<Outcome, StoreError> {
    let Some(row) = selected.filter(|_| {
        context.current_owner
            && context.phase == "Town"
            && context.special_run_kind == 0
            && context.special_run_party == 0
            && !context.raid_channel
    }) else {
        return Ok(rejected());
    };
    // Source draws once even for a malformed request, but never outside its
    // CurrentPlayer/Town/special-run/raid guards. Guaranteed mode draws too.
    let roll = random.draw(DrawKind::NextMax, 0, 10000)?;
    let roll = i32::try_from(roll)
        .ok()
        .filter(|v| (0..10000).contains(v))
        .ok_or(StoreError::InvalidRecord)?;
    let Some(inputs) = plan::prepare_inputs(row, body, roll, context.now)? else {
        return Ok(rejected());
    };
    let snapshot = store.account_snapshot(&row.account_id)?;
    let Some(result) = plan::finish(&snapshot.globals, row, roll, context.now, random, inputs)?
    else {
        return Ok(rejected());
    };
    let attempt = (|| {
        if crate::selection_session::fixed_view_revision(&snapshot, &row.account_id)?
            != context.fixed_revision
        {
            return Err(StoreError::RevisionConflict);
        }
        let selected = crate::selection_switch::source_selected_physical(&snapshot, row)?;
        let before = snapshot
            .characters
            .iter()
            .find(|physical| {
                physical.id == selected.id
                    && physical.account_id == selected.account_id
                    && physical.state_json == selected.state_json
            })
            .ok_or(StoreError::RevisionConflict)?;
        let next = crate::selection_switch::source_selected_physical(&snapshot, &result.character)?;
        let mut next =
            crate::selection_switch::commit_projection(&snapshot, before, &next, context.now)?;
        // Fixed-pool stripping and switch pruning can reserialize the JSON.
        // Match the final source write after those transforms, never its old
        // Selected/CAS input. Only string contents use the source encoder.
        next.state_json = super::source_json::state(&next.state()?)?;
        store.save_native_unique_avatar_stage(&snapshot, &next, &result.account)
    })();
    match attempt {
        Ok(prepared) => Ok(Outcome {
            prepared: Some(prepared),
            result: Some(result),
        }),
        Err(StoreError::Unavailable | StoreError::RevisionConflict | StoreError::InvalidRecord) => {
            Ok(rejected())
        }
        Err(error) => Err(error),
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
/// Caller adopts only saved current-ID authority before calling this function.
/// A failed ACK prevents every later getter; failed N13 prevents avatar/text.
pub fn publish<E>(
    outcome: Outcome,
    now: i64,
    mut send: impl FnMut(EntryPacket) -> Result<(), E>,
) -> Result<(), E>
where
    E: From<StoreError>,
{
    let Some(saved) = outcome.prepared else {
        return send(packet(1, 1787, vec![0, 0, 0]));
    };
    let result = outcome.result.ok_or(StoreError::InvalidRecord)?;
    let mut ack = vec![1, u8::from(result.upgraded)];
    ack.extend(result.product.to_le_bytes());
    ack.extend(result.value.to_le_bytes());
    send(packet(1, 1787, ack))?;
    send(packet(0, 1929, result.gauge.to_le_bytes().to_vec()))?;
    send(packet(
        0,
        13,
        // This builder projects the physical fixed pool itself. Passing the
        // logical Selected would supply canonical shared rows twice.
        crate::inventory::main_bag_body(&saved.snapshot, &saved.character, now)?,
    ))?;
    let logical =
        crate::selection_switch::source_selected_runtime(&saved.snapshot, &saved.character)?;
    // fd72 SendItemMain13Async restores old protections after main13 and
    // before returning to the caller's avatar snapshot. Use the sole reader;
    // no lock edit opcode is admitted by this C1787 dependency.
    crate::bag_protection_replay::replay(&logical.state_json, &mut send)?;
    send(packet(
        0,
        13,
        crate::avatar_inventory::bag_body(&logical, now)?,
    ))?;
    let cost = match result.request.mode {
        Mode::Crystal => "玄晶×1",
        Mode::AdvancedAvatars => "高级装扮×2（不消耗玄晶）",
        Mode::Guaranteed => "稀有装扮×2、玄晶×12",
    };
    let outcome = if result.upgraded {
        "成功"
    } else {
        "未升级"
    };
    let chance = if result.gauge == 4 { 10 } else { 5 };
    let text = format!(
        "神器装扮{outcome}，消耗{cost}。能量 {}/4，下次升级概率 {chance}%。",
        result.gauge
    );
    send(packet(
        0,
        488,
        crate::town_entry::activity_body(&text, false)?,
    ))
}
