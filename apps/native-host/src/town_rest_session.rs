//! Session assembly for the original town-rest hooks. A core C9 and its outer
//! update are separate store boundaries and separate publication boundaries.
use crate::{
    store::{
        CharacterRecord, NativeAccountSnapshot, NativeMysqlStore, StoreError, TownRestOperation,
    },
    town_entry::EntryPacket,
    town_rest::{self, TownRestCache, TownRestContext, TownRestPlan},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResetStage {
    #[default]
    None,
    BeforePublish,
    AfterPublish,
}

pub struct TownRestStep {
    pub character: CharacterRecord,
    pub cache: Option<TownRestCache>,
    pub packets: Vec<EntryPacket>,
    /// Present only after an actual successful prepare/commit. A rejected save
    /// never supplies an old snapshot as if it were a newly committed ledger.
    pub snapshot: Option<NativeAccountSnapshot>,
    pub failed_save: Option<StoreError>,
    pub reset_stage: ResetStage,
}
impl TownRestStep {
    /// Call with a trusted monotonic tick after prepare and before publishing
    /// this step's packets. The positive pause/resume and successful C9 reset
    /// occur here. A preserved timer keeps its exact original tick.
    pub fn before_publish(&mut self, tick: i64) {
        self.finish_reset(ResetStage::BeforePublish, tick);
    }
    /// Source has prepared/committed the durable duration before N4, but
    /// Display is assigned only after a successful send. Natural-zero Reset
    /// is later too; if the socket fails, LeaveRest still sees the source
    /// pre-send volatile timer against the already adopted durable row.
    pub fn cache_at_send(
        &self,
        original: &CharacterRecord,
        prior: Option<&TownRestCache>,
        operation: TownRestOperation<'_>,
        context: &TownRestContext<'_>,
    ) -> Result<Option<TownRestCache>, StoreError> {
        if !matches!(operation, TownRestOperation::Update)
            || !self.packets.iter().any(|p| p.class == 0 && p.opcode == 4)
        {
            return Ok(self.cache.clone());
        }
        let mut old =
            town_rest::restore(original, context.phase, prior, context.clock.current_tick)?;
        let seconds = old.current(context.clock.current_tick);
        if old.running != (context.phase == "Town") && seconds > 0 {
            let tick = self
                .cache
                .as_ref()
                .map_or(context.clock.reset_tick, |cache| cache.tick);
            old.reset(seconds, context.phase == "Town", tick);
        }
        Ok(Some(old))
    }

    /// Call after this step's packets have actually been published. Only the
    /// natural-zero Update reset belongs here; do not defer C9's core reset.
    pub fn after_publish(&mut self, tick: i64) {
        self.finish_reset(ResetStage::AfterPublish, tick);
    }
    fn finish_reset(&mut self, stage: ResetStage, tick: i64) {
        if self.reset_stage == stage {
            if let Some(cache) = self.cache.as_mut() {
                cache.tick = tick;
            }
            self.reset_stage = ResetStage::None;
        }
    }
}

fn pure(
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: Option<&TownRestCache>,
    operation: TownRestOperation<'_>,
    context: &TownRestContext<'_>,
) -> Result<TownRestPlan, StoreError> {
    match operation {
        TownRestOperation::Update => town_rest::update(snapshot, Some(row), cache, context),
        TownRestOperation::Leave => {
            town_rest::leave(snapshot, Some(row), &row.account_id, row.id, cache, context)
        }
        TownRestOperation::Recover(body) => {
            town_rest::plan9(snapshot, Some(row), cache, body, context)
        }
    }
}
fn reset_stage(
    row: &CharacterRecord,
    cache: Option<&TownRestCache>,
    operation: TownRestOperation<'_>,
    context: &TownRestContext<'_>,
    packets: &[EntryPacket],
    failed_save: bool,
) -> Result<ResetStage, StoreError> {
    match operation {
        TownRestOperation::Leave => Ok(ResetStage::None),
        TownRestOperation::Recover(_) => Ok(
            if !failed_save
                && packets.first().is_some_and(|packet| {
                    packet.class == 1 && packet.opcode == 9 && packet.body.first() == Some(&1)
                })
            {
                ResetStage::BeforePublish
            } else {
                ResetStage::None
            },
        ),
        TownRestOperation::Update => {
            if !context.current_owner || failed_save {
                return Ok(ResetStage::None);
            }
            let restored =
                town_rest::restore(row, context.phase, cache, context.clock.current_tick)?;
            if restored.left_ms <= 0 {
                return Ok(ResetStage::None);
            }
            Ok(if restored.current(context.clock.current_tick) == 0 {
                ResetStage::AfterPublish
            } else if restored.running != (context.phase == "Town") {
                ResetStage::BeforePublish
            } else {
                ResetStage::None
            })
        }
    }
}

/// Execute exactly one source hook. `snapshot` is the authenticated caller's
/// current physical owner snapshot, used only to reconstruct the source's
/// null-save path after a definite SQL failure. Unknown commit outcomes remain
/// errors; this function does not publish a success or failure for them.
///
/// The host publishes a Recover step before calling a separate Update step.
/// Thus a failing natural-zero post cannot retract an already sent Fail19/N4.
pub fn prepare_step(
    store: &NativeMysqlStore,
    snapshot: &NativeAccountSnapshot,
    row: &CharacterRecord,
    cache: Option<&TownRestCache>,
    operation: TownRestOperation<'_>,
    context: &TownRestContext<'_>,
) -> Result<TownRestStep, StoreError> {
    if snapshot.account.id != row.account_id
        || !snapshot.characters.iter().any(|current| current == row)
    {
        return Err(StoreError::RevisionConflict);
    }
    let planning_context = TownRestContext {
        store_ok: true,
        ..*context
    };
    let readonly = pure(snapshot, row, cache, operation, &planning_context)?;
    if readonly.candidate.is_none() {
        if readonly.character.as_ref() != Some(row) {
            return Err(StoreError::InvalidRecord);
        }
        let stage = reset_stage(row, cache, operation, context, &readonly.packets, false)?;
        // The original hook uses the selected role and in-memory timer only.
        // In particular a displayed heartbeat, invalid C9, inactive free C9,
        // and SaveTownRest's same-value shortcut do not open a SQL transaction.
        return Ok(TownRestStep {
            character: readonly.character.ok_or(StoreError::InvalidRecord)?,
            cache: readonly.cache,
            packets: readonly.packets,
            snapshot: None,
            failed_save: None,
            reset_stage: stage,
        });
    }
    match store.prepare_town_rest(row, cache, operation, context) {
        Ok((prepared, next_cache)) => {
            let stage = reset_stage(row, cache, operation, context, &prepared.packets, false)?;
            Ok(TownRestStep {
                character: prepared.character,
                cache: next_cache,
                packets: prepared.packets,
                snapshot: Some(prepared.snapshot),
                failed_save: None,
                reset_stage: stage,
            })
        }
        Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
            let context = TownRestContext {
                store_ok: false,
                ..*context
            };
            let plan = pure(snapshot, row, cache, operation, &context)?;
            Ok(TownRestStep {
                character: plan.character.ok_or(StoreError::InvalidRecord)?,
                cache: plan.cache,
                packets: plan.packets,
                snapshot: None,
                failed_save: Some(error),
                reset_stage: ResetStage::None,
            })
        }
        Err(error) => Err(error),
    }
}

/// Publish the original core in order, stopping at the first transport failure.
/// The host adopts the saved character and pre-send timer before this boundary.
pub fn publish(
    packets: Vec<EntryPacket>,
    mut send: impl FnMut(EntryPacket) -> std::io::Result<()>,
) -> std::io::Result<()> {
    for packet in packets {
        send(packet)?;
    }
    Ok(())
}

/// SelectedUserInfo549For (SelectBurst) is an equipment-free mode1
/// and does NOT call ApplyTownRest. The later Town full profile does.
pub fn selection_full_profile(
    stage: crate::selection_session::SelectionServiceStage,
    packet: &EntryPacket,
) -> bool {
    stage != crate::selection_session::SelectionServiceStage::SelectBurst
        && packet.class == 0
        && packet.opcode == 2
        && packet.body.first() == Some(&1)
}

/// Build the same full-profile hook used by C4 and town actor refreshes. It
/// resets Display only when a nonempty profile is actually being built; the
/// regular post-core Update then publishes the restored native N4 value.
pub fn profile(
    selected: Option<&CharacterRecord>,
    phase: &str,
    cache: Option<&TownRestCache>,
    tick: i64,
    profile_nonempty: bool,
) -> Result<Option<TownRestCache>, StoreError> {
    town_rest::on_profile(selected, phase, cache, tick, profile_nonempty)
}

/// C7 clears Selected before UnregisterOnline/LeaveRest. Read the latest
/// physical old row from the actual owner roster instead of reusing the now
/// absent Selected value or an earlier C4/command snapshot.
/// The caller supplies IDs from the online registry entries still owned by
/// this session, matching UnregisterOnline; an earlier selected ID alone is
/// not a reason to save an already unregistered session's timer.
pub fn leave_after_deselect(
    store: &NativeMysqlStore,
    owner: &str,
    old_character: u16,
    cache: &mut Option<TownRestCache>,
    context: &TownRestContext<'_>,
) -> Result<Option<TownRestStep>, StoreError> {
    leave_registered(store, owner, old_character, &mut None, cache, context)
}

/// Original UnregisterOnline calls LeaveRest after C4 has assigned its new
/// Selected, after C7 cleared Selected, or while disconnect retains Selected.
/// The old registered ID alone chooses the timer; a matching Selected row is
/// the source store input, otherwise the old row is looked up freshly.
/// Only a successful save of the currently Selected ID updates Selected.
pub fn leave_registered(
    store: &NativeMysqlStore,
    owner: &str,
    old_character: u16,
    selected: &mut Option<CharacterRecord>,
    cache: &mut Option<TownRestCache>,
    context: &TownRestContext<'_>,
) -> Result<Option<TownRestStep>, StoreError> {
    leave_registered_with_revision(store, owner, old_character, selected, cache, context, true)
}

/// Source's otherwise identical role JSON can have a stale transient
/// fixed-material version. Remove the old rest timer as normal, but do not
/// accept a stale selected view's attempted physical CAS.
pub fn leave_registered_with_revision(
    store: &NativeMysqlStore,
    owner: &str,
    old_character: u16,
    selected: &mut Option<CharacterRecord>,
    cache: &mut Option<TownRestCache>,
    context: &TownRestContext<'_>,
    selected_revision_current: bool,
) -> Result<Option<TownRestStep>, StoreError> {
    if cache
        .as_ref()
        .is_none_or(|cache| cache.character != old_character)
    {
        return Ok(None);
    }
    // Removal precedes FindCharacter and the actual store attempt, including
    // a missing row or an owner lookup/save failure.
    let detached = cache.take();
    if detached.as_ref().is_none_or(|cache| cache.left_ms <= 0) {
        return Ok(None);
    }
    let selected_row = selected
        .as_ref()
        .filter(|row| row.id == old_character)
        .cloned();
    if let Some(row) = selected_row.as_ref() {
        if row.account_id != owner {
            return Ok(None);
        }
        let seconds = town_rest::rest_seconds(row)?;
        if seconds == 0
            || detached
                .as_ref()
                .is_some_and(|cache| cache.current(context.clock.current_tick) == seconds)
        {
            return Ok(Some(TownRestStep {
                character: row.clone(),
                cache: None,
                packets: Vec::new(),
                snapshot: None,
                failed_save: None,
                reset_stage: ResetStage::None,
            }));
        }
    }
    let snapshot = store.account_snapshot(owner)?;
    let row = selected_row.as_ref().or_else(|| {
        snapshot
            .characters
            .iter()
            .find(|row| row.id == old_character)
    });
    let Some(row) = row else {
        return Ok(None);
    };
    // Source CommitCharacterState compares id, owner and exact raw state,
    // not Name/Level/Job metadata. A stale hidden fixed revision still defeats
    // this CAS. The old timer was already removed in either case.
    let current = snapshot.characters.iter().find(|current| {
        current.id == row.id
            && current.account_id == row.account_id
            && current.state_json == row.state_json
            && current.slot == row.slot
    });
    let rejected = || TownRestStep {
        character: row.clone(),
        cache: None,
        packets: Vec::new(),
        snapshot: None,
        failed_save: Some(StoreError::RevisionConflict),
        reset_stage: ResetStage::None,
    };
    let Some(current) = current else {
        return Ok(Some(rejected()));
    };
    if selected_row.is_some() && !selected_revision_current {
        return Ok(Some(rejected()));
    }
    let step = if current == row {
        prepare_step(
            store,
            &snapshot,
            row,
            detached.as_ref(),
            TownRestOperation::Leave,
            context,
        )?
    } else {
        // For an equal raw row with stale metadata, the source candidate
        // retains the old Selected header and persists that exact SaveFile.
        // The world stage binds the *actual* current before row and revision.
        let plan = town_rest::leave(
            &snapshot,
            Some(row),
            owner,
            old_character,
            detached.as_ref(),
            context,
        )?;
        if let Some(candidate) = plan.candidate {
            match store.save_native_world_stage(&snapshot, &candidate, &snapshot.globals, true) {
                Ok(saved) => TownRestStep {
                    character: saved.character,
                    cache: None,
                    packets: Vec::new(),
                    snapshot: Some(saved.snapshot),
                    failed_save: None,
                    reset_stage: ResetStage::None,
                },
                Err(error @ (StoreError::Unavailable | StoreError::RevisionConflict)) => {
                    TownRestStep {
                        failed_save: Some(error),
                        ..rejected()
                    }
                }
                Err(error) => return Err(error),
            }
        } else {
            TownRestStep {
                failed_save: None,
                ..rejected()
            }
        }
    };
    if selected.as_ref().is_some_and(|row| row.id == old_character) && step.failed_save.is_none() {
        *selected = Some(step.character.clone());
    }
    Ok(Some(step))
}

/// The existing C42 producer includes the original wrapper's final N4. Adopt
/// its published value when applying RecordRetreat's timer reset, so a later
/// global Update does not publish that same N4 twice. No packet is removed or
/// synthesized, and mismatching native stamina is an integration error.
pub fn retreat_cache(
    row: &CharacterRecord,
    cache: Option<&TownRestCache>,
    reset_seconds: Option<u16>,
    published: &[EntryPacket],
    tick: i64,
) -> Result<Option<TownRestCache>, StoreError> {
    let Some(seconds) = reset_seconds else {
        return Ok(cache.cloned());
    };
    if seconds != 600 {
        return Err(StoreError::InvalidRecord);
    }
    let mut next = town_rest::reset(row, i32::from(seconds), true, tick);
    let mut seen = false;
    for packet in published
        .iter()
        .filter(|packet| packet.class == 0 && packet.opcode == 4)
    {
        if seen || packet.compressed || packet.body != [town_rest::stamina(i32::from(seconds))] {
            return Err(StoreError::InvalidRecord);
        }
        seen = true;
        next.display = i32::from(packet.body[0]);
    }
    Ok(Some(next))
}
