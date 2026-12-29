//! Shared auction loader with original pending recovery before Journey restore.
use crate::{
    activity_control::ActivitySnapshot,
    store::{CharacterRecord, PreparedSessionCommand},
    town_entry::EntryPacket,
};
use crate::{
    journey::NativeJourneyCatalog,
    store::{JourneyDocument, NativeAccountSnapshot, NativeMysqlStore, StoreError},
};
use serde_json::Value;

#[derive(Clone)]
pub struct State {
    pub snapshot: NativeAccountSnapshot,
    pub selected: Option<CharacterRecord>,
    pub auction: Option<JourneyDocument>,
    pub reminder: i64,
    pub queued_bytes: i32,
    pub before_reply: bool,
    pub clock_character: Option<u16>,
}
pub struct Context<'a> {
    pub current_owner: bool,
    pub phase: &'a str,
    pub special_kind: u8,
    pub special_party: u32,
    pub raid_channel: bool,
    pub fixed_revision: Option<i64>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stage {
    Guard,
    Load,
    Pending,
    Receipt,
    Flatten,
    Adopted,
    Inventory,
    Mailbox,
    MailReceipt,
    BeforeResult,
    Result,
}
pub struct Outcome {
    pub state: State,
    pub prepared: Option<PreparedSessionCommand>,
    pub caught: Vec<(Stage, StoreError)>,
    pub failure: Option<(Stage, StoreError)>,
}
pub struct Callbacks<C, A, M, P> {
    pub clock: C,
    pub configuration: A,
    pub mark_reply: M,
    pub publish: P,
}
struct Input<'a, 'b> {
    store: &'a NativeMysqlStore,
    body: &'a [u8],
    context: &'a Context<'b>,
}
pub fn execute<C, A, M, P>(
    store: &NativeMysqlStore,
    state: State,
    body: &[u8],
    context: &Context<'_>,
    callbacks: Callbacks<C, A, M, P>,
) -> Outcome
where
    C: FnMut() -> Result<i64, StoreError>,
    A: FnMut() -> Result<ActivitySnapshot, StoreError>,
    M: FnMut() -> Result<i32, StoreError>,
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
{
    execute_with_random(
        store,
        state,
        body,
        context,
        callbacks,
        &mut crate::ordinary3_combat::TrustedLootRandom,
        None,
    )
}
/// Captured server-side entropy is reserved for source parity fixtures. The
/// production host calls execute(), which owns both system draws and its GUID.
pub fn execute_with_random<C, A, M, P, R>(
    store: &NativeMysqlStore,
    state: State,
    body: &[u8],
    context: &Context<'_>,
    mut callbacks: Callbacks<C, A, M, P>,
    random: &mut R,
    receipt: Option<&str>,
) -> Outcome
where
    C: FnMut() -> Result<i64, StoreError>,
    A: FnMut() -> Result<ActivitySnapshot, StoreError>,
    M: FnMut() -> Result<i32, StoreError>,
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
    R: crate::ordinary3_combat::LootRandom,
{
    let mut out = Outcome {
        state,
        prepared: None,
        caught: Vec::new(),
        failure: None,
    };
    if let Err(error) = inner(
        Input {
            store,
            body,
            context,
        },
        &mut out,
        &mut callbacks,
        random,
        receipt,
    ) {
        out.failure = Some(error);
    }
    out
}
fn inner<C, A, M, P, R>(
    input: Input<'_, '_>,
    out: &mut Outcome,
    callbacks: &mut Callbacks<C, A, M, P>,
    random: &mut R,
    receipt: Option<&str>,
) -> Result<(), (Stage, StoreError)>
where
    C: FnMut() -> Result<i64, StoreError>,
    A: FnMut() -> Result<ActivitySnapshot, StoreError>,
    M: FnMut() -> Result<i32, StoreError>,
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
    R: crate::ordinary3_combat::LootRandom,
{
    let Input {
        store,
        body,
        context,
    } = input;
    let request = super::read(body);
    if request.is_none()
        || !can_use(&out.state, context, &mut callbacks.configuration)
            .map_err(|e| fault(Stage::Guard, e))?
    {
        let message = if context.current_owner && out.state.selected.is_some() {
            Some(
                if !(callbacks.configuration)()
                    .map_err(|e| fault(Stage::Guard, e))?
                    .enabled(super::EVENT)
                {
                    "土罐活动当前未开启，袖珍罐已保留。"
                } else {
                    "未能开罐。请在普通城镇重新选择土罐的袖珍罐。"
                },
            )
        } else {
            None
        };
        return deny(out, message, false, &mut callbacks.publish);
    }
    let request = request.ok_or_else(|| fault(Stage::Guard, StoreError::InvalidRecord))?;
    let before = out
        .state
        .selected
        .clone()
        .ok_or_else(|| fault(Stage::Guard, StoreError::InvalidRecord))?;
    if out.state.clock_character != Some(before.id) {
        out.state.clock_character = Some(before.id);
        out.state.reminder = 0;
        out.state.queued_bytes = 0;
        out.state.before_reply = false;
    }
    emit(out, Stage::Guard, &[], &mut callbacks.publish)?;
    if out.state.before_reply {
        return deny(
            out,
            Some("土罐 · 上一批结果发出前已收到这次请求，本次未再扣罐或寄信。"),
            true,
            &mut callbacks.publish,
        );
    }
    let schedule = (callbacks.configuration)()
        .map_err(|e| fault(Stage::Guard, e))?
        .revision;
    let caught = initialize_auction_cache(store, &out.state.snapshot, &mut out.state.auction)
        .map_err(|e| fault(Stage::Load, e))?;
    out.caught
        .extend(caught.into_iter().map(|e| (Stage::Load, e)));
    emit(out, Stage::Load, &[], &mut callbacks.publish)?;
    let generic = "本次未消耗袖珍罐。开罐未成功。请确认账号状态并重试。";
    if !can_use(&out.state, context, &mut callbacks.configuration)
        .map_err(|e| fault(Stage::Guard, e))?
    {
        return deny(out, Some(generic), false, &mut callbacks.publish);
    }
    let document = out
        .state
        .auction
        .as_ref()
        .and_then(|a| a.document.as_ref())
        .ok_or_else(|| fault(Stage::Load, StoreError::InvalidRecord))?
        .clone();
    let location = "本次未消耗袖珍罐。请回到普通城镇，确认袖珍罐所在栏位和道具锁后重试。";
    if super::journal::prior_revision(&document, &before.account_id)
        .map_err(|e| fault(Stage::Guard, e))?
        .is_none()
        || schedule
            != (callbacks.configuration)()
                .map_err(|e| fault(Stage::Guard, e))?
                .revision
        || !can_use(&out.state, context, &mut callbacks.configuration)
            .map_err(|e| fault(Stage::Guard, e))?
        || context.raid_channel
    {
        return deny(out, Some(location), false, &mut callbacks.publish);
    }
    let now = (callbacks.clock)().map_err(|e| fault(Stage::Guard, e))?;
    let state = before.state().map_err(|e| fault(Stage::Guard, e))?;
    let slot = i32::from(request.slot);
    let end = 96 + crate::tutorial_flags::expansion(&state);
    let inventory = crate::period_inventory::effective_inventory(&state, now);
    if crate::tutorial_flags::locked(&state, slot)
        || !((3..=8).contains(&slot) || (65..=end).contains(&slot))
        || inventory.iter().filter(|i| i.0 == slot).count() != 1
        || !inventory
            .iter()
            .any(|i| i.0 == slot && i.1 == super::JAR && i.2 > 0)
    {
        return deny(out, Some(location), false, &mut callbacks.publish);
    }
    let Some(cost) = super::debit(&before, request, now).map_err(|e| fault(Stage::Guard, e))?
    else {
        return deny(
            out,
            Some(&format!(
                "本次未消耗袖珍罐。需要{}个可用的土罐袖珍罐，请核对数量和道具锁。",
                request.count()
            )),
            false,
            &mut callbacks.publish,
        );
    };
    let draws =
        super::roll_with_random(request.count(), random).map_err(|e| fault(Stage::Guard, e))?;
    let distribution = super::distribute(
        &cost,
        &draws,
        (callbacks.clock)().map_err(|e| fault(Stage::Guard, e))?,
    )
    .map_err(|e| fault(Stage::Guard, e))?;
    let unsaved = "本次未消耗袖珍罐。奖励未保存，请检查活动状态后重试。";
    if schedule
        != (callbacks.configuration)()
            .map_err(|e| fault(Stage::Guard, e))?
            .revision
        || !can_use(&out.state, context, &mut callbacks.configuration)
            .map_err(|e| fault(Stage::Guard, e))?
    {
        return deny(out, Some(unsaved), false, &mut callbacks.publish);
    }
    let mail_enabled = if distribution.letters.is_empty() {
        true
    } else {
        (callbacks.configuration)()
            .map_err(|e| fault(Stage::Guard, e))?
            .enabled(super::EVENT)
    };
    let receipt = match receipt {
        Some(key) => super::journal::key(key),
        None => super::journal::new_key(),
    }
    .map_err(|e| fault(Stage::Pending, e))?;
    let Some(plan) = super::journal::prepare_distribution(
        &document,
        &before,
        &draws,
        &receipt,
        (callbacks.clock)().map_err(|e| fault(Stage::Guard, e))?,
        mail_enabled,
        distribution,
    )
    .map_err(|e| fault(Stage::Guard, e))?
    else {
        return deny(out, Some(unsaved), false, &mut callbacks.publish);
    };
    commit_and_publish(
        store,
        out,
        context,
        callbacks,
        Purchase {
            before: &before,
            request,
            draws: &draws,
            plan,
        },
    )
}
struct Purchase<'a> {
    before: &'a CharacterRecord,
    request: super::Request,
    draws: &'a [super::Draw],
    plan: super::journal::BatchPlan,
}
fn receipt_save(
    store: &NativeMysqlStore,
    before: &CharacterRecord,
    plan: &super::journal::BatchPlan,
    context: &Context<'_>,
) -> Result<PreparedSessionCommand, StoreError> {
    let current = store.account_snapshot(&before.account_id)?;
    let physical = current
        .characters
        .iter()
        .find(|row| row.id == before.id && row.account_id == before.account_id)
        .ok_or(StoreError::RevisionConflict)?;
    if crate::selection_session::fixed_view_revision(&current, &before.account_id)?
        != context.fixed_revision
        || crate::selection_switch::source_selected_runtime(&current, physical)? != *before
    {
        return Err(StoreError::RevisionConflict);
    }
    let mut candidate =
        crate::selection_switch::source_selected_physical(&current, &plan.character)?;
    candidate.state_json = crate::source_state_json::state(&candidate.state()?)?;
    let mut globals = current.globals.clone();
    globals["LatestAuctionChange"] = serde_json::json!(plan.key);
    // CommitAuctionEdits directly StageRoster/SaveFile. No switch pruning and
    // no extra receipt document is folded into this world/role transaction.
    store.save_native_world_stage(&current, &candidate, &globals, true)
}
fn commit_and_publish<C, A, M, P>(
    store: &NativeMysqlStore,
    out: &mut Outcome,
    context: &Context<'_>,
    callbacks: &mut Callbacks<C, A, M, P>,
    purchase: Purchase<'_>,
) -> Result<(), (Stage, StoreError)>
where
    C: FnMut() -> Result<i64, StoreError>,
    A: FnMut() -> Result<ActivitySnapshot, StoreError>,
    M: FnMut() -> Result<i32, StoreError>,
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
{
    let Purchase {
        before,
        request,
        draws,
        plan,
    } = purchase;
    let original = out
        .state
        .auction
        .as_ref()
        .and_then(|a| a.document.as_ref())
        .ok_or_else(|| fault(Stage::Pending, StoreError::InvalidRecord))?
        .clone();
    let expected = out
        .state
        .auction
        .as_ref()
        .ok_or_else(|| fault(Stage::Pending, StoreError::InvalidRecord))?;
    match store.commit_auction_document(expected, plan.pending.clone()) {
        Ok(saved) => {
            out.state
                .auction
                .as_mut()
                .ok_or_else(|| fault(Stage::Pending, StoreError::InvalidRecord))?
                .revision = saved.revision
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            return Err(fault(Stage::Pending, StoreError::CommitOutcomeUnknown));
        }
        Err(error) => {
            out.caught.push((Stage::Pending, error));
            return deny(
                out,
                Some("本次未消耗袖珍罐。奖励未保存，请检查活动状态后重试。"),
                false,
                &mut callbacks.publish,
            );
        }
    }
    emit(out, Stage::Pending, &[], &mut callbacks.publish)?;
    match receipt_save(store, before, &plan, context) {
        Ok(saved) => {
            out.state.snapshot = saved.snapshot.clone();
            out.prepared = Some(saved);
        }
        Err(StoreError::CommitOutcomeUnknown) => {
            return Err(fault(Stage::Receipt, StoreError::CommitOutcomeUnknown));
        }
        Err(error) => out.caught.push((Stage::Receipt, error)),
    }
    emit(out, Stage::Receipt, &[], &mut callbacks.publish)?;
    let paid = out.prepared.is_some();
    let flattened = if paid {
        plan.flattened.clone()
    } else {
        original
    };
    let expected = out
        .state
        .auction
        .as_mut()
        .ok_or_else(|| fault(Stage::Flatten, StoreError::InvalidRecord))?;
    expected.document = Some(flattened.clone());
    match store.commit_auction_document(expected, flattened) {
        Ok(saved) => *expected = saved,
        Err(StoreError::CommitOutcomeUnknown) => {
            return Err(fault(Stage::Flatten, StoreError::CommitOutcomeUnknown));
        }
        Err(error) => out.caught.push((Stage::Flatten, error)),
    }
    emit(out, Stage::Flatten, &[], &mut callbacks.publish)?;
    if !paid {
        return deny(
            out,
            Some("本次未消耗袖珍罐。奖励未保存，请检查活动状态后重试。"),
            false,
            &mut callbacks.publish,
        );
    }
    // ApplyTicketRow happens only after CommitAuctionChange's final save
    // attempt returns, even when that independent document save was caught.
    out.state.selected = Some(plan.character.clone());
    emit(out, Stage::Adopted, &[], &mut callbacks.publish)?;
    super::publication::inventory(
        before,
        &plan.character,
        (callbacks.clock)().map_err(|e| fault(Stage::Inventory, e))?,
        |packet| (callbacks.publish)(out, Stage::Inventory, &[packet]),
    )
    .map_err(|e| fault(Stage::Inventory, e))?;
    if !plan.letters.is_empty() {
        let document = out
            .state
            .auction
            .as_ref()
            .and_then(|a| a.document.as_ref())
            .ok_or_else(|| fault(Stage::Mailbox, StoreError::InvalidRecord))?;
        let unread = crate::mailbox::unread(
            document,
            &plan.character,
            (callbacks.clock)().map_err(|e| fault(Stage::Mailbox, e))?,
        )
        .map_err(|e| fault(Stage::Mailbox, e))?;
        if let Err(error) = emit(
            out,
            Stage::Mailbox,
            &[super::publication::packet(
                0,
                99,
                unread.to_le_bytes().to_vec(),
            )],
            &mut callbacks.publish,
        ) {
            // AlarmMailbox's SendToSession catches its failed transport; the
            // handler then reaches reminder assignment before its final ACK
            // observes the disconnected transport and throws.
            out.state.reminder = plan.batch["Revision"]
                .as_i64()
                .ok_or_else(|| fault(Stage::BeforeResult, StoreError::InvalidRecord))?;
            return Err(error);
        }
        for packet in super::publication::mail_receipt(&plan.character, &plan.letters)
            .map_err(|e| fault(Stage::MailReceipt, e))?
        {
            emit(out, Stage::MailReceipt, &[packet], &mut callbacks.publish)?;
        }
    }
    out.state.reminder = plan.batch["Revision"]
        .as_i64()
        .ok_or_else(|| fault(Stage::BeforeResult, StoreError::InvalidRecord))?;
    out.state.queued_bytes = (callbacks.mark_reply)().map_err(|e| fault(Stage::BeforeResult, e))?;
    if out.state.queued_bytes < 0 {
        return Err(fault(Stage::BeforeResult, StoreError::InvalidRecord));
    }
    emit(out, Stage::BeforeResult, &[], &mut callbacks.publish)?;
    emit(
        out,
        Stage::Result,
        &[super::publication::packet(
            1,
            1956,
            super::reply(request.mode, draws).map_err(|e| fault(Stage::Result, e))?,
        )],
        &mut callbacks.publish,
    )
}
fn fault(stage: Stage, error: StoreError) -> (Stage, StoreError) {
    (stage, error)
}
fn emit<P>(
    out: &Outcome,
    stage: Stage,
    packets: &[EntryPacket],
    publisher: &mut P,
) -> Result<(), (Stage, StoreError)>
where
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
{
    publisher(out, stage, packets).map_err(|e| fault(stage, e))
}
fn can_use<C>(
    state: &State,
    context: &Context<'_>,
    configuration: &mut C,
) -> Result<bool, StoreError>
where
    C: FnMut() -> Result<ActivitySnapshot, StoreError>,
{
    if !context.current_owner
        || context.phase != "Town"
        || context.special_kind != 0
        || context.special_party != 0
        || state
            .selected
            .as_ref()
            .is_none_or(|r| r.account_id != state.snapshot.account.id)
    {
        return Ok(false);
    }
    Ok(configuration()?.enabled(super::EVENT))
}
fn deny<P>(
    out: &Outcome,
    message: Option<&str>,
    short_only: bool,
    publisher: &mut P,
) -> Result<(), (Stage, StoreError)>
where
    P: FnMut(&Outcome, Stage, &[EntryPacket]) -> Result<(), StoreError>,
{
    emit(
        out,
        Stage::Result,
        &[super::publication::packet(1, 1956, vec![0, 20, 0])],
        publisher,
    )?;
    if let Some(message) = message {
        let packets = if short_only {
            vec![super::publication::text(message, false).map_err(|e| fault(Stage::Result, e))?]
        } else {
            super::publication::feedback(message).map_err(|e| fault(Stage::Result, e))?
        };
        for packet in packets {
            emit(out, Stage::Result, &[packet], publisher)?;
        }
    }
    Ok(())
}

/// No cache reload once initialized. The stored payload and runtime cache may
/// differ at the same revision after a caught cleanup write failure.
pub fn initialize_auction_cache(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    cache: &mut Option<JourneyDocument>,
) -> Result<Vec<StoreError>, StoreError> {
    if cache.is_some() {
        return Ok(Vec::new());
    }
    let mut loaded = store.load_journey_document()?;
    let mut input = loaded.document.clone();
    let null_festivals = input
        .as_ref()
        .is_some_and(|doc| doc.get("Festivals").is_some_and(Value::is_null));
    if null_festivals {
        input.as_mut().ok_or(StoreError::InvalidRecord)?["Festivals"] = serde_json::json!({});
    }
    let mut document = NativeJourneyCatalog::pinned()?.document(input.as_ref())?;
    // The original typed deserializer reads foreign Journey books before it
    // can attempt pending recovery or persist the recovered mailbox.
    crate::mailbox_commands::mail_record::decode(&mut document)?;
    crate::ordinary3_session::decode_auction_journeys(&mut document)?;
    if null_festivals {
        document["Festivals"] = Value::Null;
    }
    let latest = match snapshot.globals.get("LatestAuctionChange") {
        None => "00000000-0000-0000-0000-000000000000",
        Some(value) => value.as_str().ok_or(StoreError::InvalidRecord)?,
    };
    let (mut document, pending) = super::journal::recover(&document, latest)?;
    let mut caught = Vec::new();
    if pending {
        match store.commit_auction_document(&loaded, document.clone()) {
            Ok(saved) => loaded.revision = saved.revision,
            Err(StoreError::CommitOutcomeUnknown) => return Err(StoreError::CommitOutcomeUnknown),
            Err(error) => caught.push(error),
        }
    }
    // Keep the original cleanup-before-RestoreJourneyKills order, including
    // its already-durable prefix if the later restore rejects saved data.
    crate::ordinary3_session::restore_journey_kills(&snapshot.globals, &mut document)?;
    loaded.document = Some(document);
    *cache = Some(loaded);
    Ok(caught)
}
