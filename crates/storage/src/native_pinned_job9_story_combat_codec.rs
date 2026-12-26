//! NPD2: bounded canonical ordinary DGN3 history with one current XP and
//! one current asset value. Only a closed first traversal, no settlement,
//! reward, runtime observer restore, or real role mutation.
use crate::{
    native_birth_codec::crc32,
    native_current_role_assets_codec::NativeCurrentRoleAssetsCodec,
    native_job9_story_combat_transcript::{ObservedStoryWear, StoryTranscriptProjection},
    native_job9_story_run_xp_candidate::{NativeJob9StoryDeathFacts, NativeJob9StoryObservedEvent},
    native_pinned_job9_first_combat_codec::NativeJob9FirstCombatFacts,
    native_pinned_job9_story_entry_codec::{
        MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES, NativePinnedJob9StoryEntryCodec,
        ValidatedNativePinnedJob9StoryEntryPayload,
    },
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition,
    native_current_role_assets::{
        NativeAssetPosition, NativeAssetScope, NativeCurrentAssetObservation,
        NativeCurrentGearAttributes, NativeCurrentGearInstance, NativeCurrentGearMetadata,
        NativeCurrentRoleAssets, NativeObservedValue, NativeRecordPresence,
    },
    native_dgn3_ground_roll::{NativeDgn3GroundFacts, plan_native_dgn3_ground_roll},
    native_dgn3_starter_wear::NativeDgn3WearDraw,
    native_early_story3145::{ActorObservation, CurrentRoomObservation, DUNGEON, MAZE, QUEST},
    native_early_story3145_run::{CombatObservation, LoadObservation, MoveObservation},
    native_early_story3145_terminal::{
        QuestLedger, ReadyCandidate, RoleVersion, TerminalObservation, plan_ready,
    },
    native_entry_state::NativeEntryRoleState,
    native_initial_career::InitialSkill,
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::{FreshStarterAttributes, starter_equipment_metadata},
    native_story::RoomPhase,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPD2";
const MAX_RECORDS: usize = 45;
pub const MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES + 16_384;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ObservedCombatHistory {
    Load(LoadObservation),
    Move(MoveObservation),
    Death {
        observation: CombatObservation,
        facts: NativeJob9FirstCombatFacts,
        ground: NativeDgn3GroundFacts,
        samples: Vec<u64>,
    },
    Wear {
        observation: CombatObservation,
        facts: NativeJob9FirstCombatFacts,
        outcome: ObservedStoryWear,
    },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9StoryCombatError {
    InvalidPayload,
    WrongScope,
    Paid,
    Transcript,
    Ground,
    Assets,
    NotReady,
    Overflow,
}
type E = NativePinnedJob9StoryCombatError;

/// Historical evidence only, not externally issued actual receipt. Live
/// values are decoded once, independently checked against the transcript.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9StoryCombat {
    paid: ValidatedNativePinnedJob9StoryEntryPayload,
    paid_bytes: Vec<u8>,
    entry: NativeEntryRoleState,
    transcript: StoryTranscriptProjection,
    history_bytes: Vec<u8>,
    progression: OriginalLevelXp,
    assets: NativeCurrentRoleAssets,
    ready: bool,
}
impl ValidatedNativePinnedJob9StoryCombat {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.paid.identity()
    }
    pub fn paid_witness(&self) -> &ValidatedNativePinnedJob9StoryEntryPayload {
        &self.paid
    }
    pub fn paid_entry_witness(&self) -> &NativeEntryRoleState {
        &self.entry
    }
    pub fn revision(&self) -> u64 {
        self.assets.scope().role_revision
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }
    pub fn live_assets(&self) -> &NativeCurrentRoleAssets {
        &self.assets
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        self.paid.quest().current_skills()
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.paid.quest().current_skill_paid_sp()
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        self.paid.quest().raw_accepted_quests()
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        self.paid.quest().raw_completed_quests()
    }
    pub fn quest_ready(&self) -> bool {
        self.ready
    }
    pub fn complete_observation(&self) -> bool {
        self.transcript.complete_observation()
    }
    pub fn observed_visit(&self) -> dof100_domain::native_early_story3145_run::RoomVisit {
        self.transcript.run().visit()
    }
    pub fn observed_loaded(&self) -> bool {
        self.transcript.run().loaded()
    }
    pub fn history_revision(&self) -> u64 {
        self.transcript.stamp().transcript_revision
    }
    pub fn awaiting_first_room_wear(&self) -> bool {
        self.transcript.awaiting_first_room_wear()
    }
    /// Descriptive source observer used only to validate a later pure clear candidate.
    pub(crate) fn terminal_source_observation(
        &self,
    ) -> &dof100_domain::native_early_story3145_run::EarlyStoryRunObservation {
        self.transcript.run().run_observation()
    }
    pub fn observed_ground(
        &self,
    ) -> &[dof100_domain::native_dgn3_ground_ledger::NativeDgn3GroundRecord] {
        self.transcript.ground_observations()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedJob9StoryCombat {
    payload: ValidatedNativePinnedJob9StoryCombat,
    bytes: Vec<u8>,
}
impl PreparedNativePinnedJob9StoryCombat {
    pub fn payload(&self) -> &ValidatedNativePinnedJob9StoryCombat {
        &self.payload
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
pub struct NativePinnedJob9StoryCombatCodec {
    generation: NonZeroU64,
    paid: NativePinnedJob9StoryEntryCodec,
    assets: NativeCurrentRoleAssetsCodec,
}
const CLOSED: NativeJob9FirstCombatFacts = NativeJob9FirstCombatFacts {
    death: NativeJob9StoryDeathFacts {
        opal_active: Some(false),
        growth_contract_active: Some(false),
        settlement_started: Some(false),
        settlement_published: Some(false),
    },
    activity_side_effects_possible: Some(false),
    adventure_refresh_due: Some(false),
    festival_refresh_due: Some(false),
    pending_account_callback: Some(false),
    pet_or_other_quest_side_effects_possible: Some(false),
    repair_contract_active: Some(false),
    broken_equipment: Some(false),
    special_run_active: Some(false),
};
fn room(t: &StoryTranscriptProjection) -> CurrentRoomObservation {
    CurrentRoomObservation {
        entry: t.run().visit().entry,
        quest: QUEST,
        dungeon: DUNGEON,
        maze: MAZE,
        map: t.run().visit().map,
        phase: RoomPhase::Loaded,
        selected: true,
        ordinary_story: true,
        active_eligible_quest: true,
        completed_quest: false,
    }
}
fn ground_facts(t: &StoryTranscriptProjection) -> NativeDgn3GroundFacts {
    NativeDgn3GroundFacts {
        entry: Some(t.run().visit().entry),
        job: Some(9),
        raw_grow: Some(0),
        character_level: Some(t.run().projected_xp().level()),
        difficulty: Some(0),
        party_members: Some(1),
        world_rate_percent: Some(100),
        equipment_rate_percent: Some(100),
        first_death_observed: Some(true),
        ordinary_story_drop_enabled: Some(true),
        settlement_started: Some(false),
        settlement_published: Some(false),
        activity_drops_active: Some(false),
        mod_drops_active: Some(false),
        special_run_active: Some(false),
        opal_active: Some(false),
        growth_contract_active: Some(false),
    }
}
fn observed_actor(e: CombatObservation) -> ActorObservation {
    ActorObservation {
        entry: e.visit.entry,
        map: e.visit.map,
        placement: e.placement,
        template: e.template,
    }
}
/// Canonical current asset value reconstructed from the independently
/// verified narrow historical six-instance projection. Never an arbitrary
/// asset acquisition or replacement, and no second live starter record.
fn projected_assets(
    t: &StoryTranscriptProjection,
    ready: bool,
) -> Result<NativeCurrentRoleAssets, E> {
    let stamp = t.stamp();
    let scope = NativeAssetScope {
        realm: stamp.scope.realm,
        owner: stamp.scope.owner,
        role: stamp.scope.character,
        role_revision: stamp
            .projected_role_revision
            .checked_add(u64::from(ready))
            .ok_or(E::Overflow)?,
        asset_revision: stamp.projected_asset_revision,
    };
    let mut gear = Vec::with_capacity(6);
    for row in t.projected_starter().instances() {
        if row.locked || row.attributes != FreshStarterAttributes::NoExplicitRecords {
            return Err(E::Assets);
        }
        let item = u32::try_from(row.item.get()).map_err(|_| E::Assets)?;
        let metadata = starter_equipment_metadata(item).ok_or(E::Assets)?;
        let BirthEquipmentPosition::Worn(slot) = row.position else {
            return Err(E::Assets);
        };
        gear.push(NativeCurrentGearInstance {
            local_id: row.local_id,
            item,
            quantity: row.quantity,
            position: NativeAssetPosition::Worn(slot.internal_slot()),
            metadata: NativeCurrentGearMetadata::Known {
                minimum_level: metadata.minimum_level,
                rarity: metadata.rarity,
                native_part: metadata.slot.internal_slot(),
                maximum_durability: metadata.max_durability,
                offhand_allowed: None,
            },
            attributes: NativeCurrentGearAttributes {
                durability: NativeObservedValue::Recorded(row.current_durability),
                unsealed: NativeObservedValue::KnownAbsent,
                craft: NativeObservedValue::KnownAbsent,
                change_ability: NativeRecordPresence::KnownAbsent,
                other_records: NativeRecordPresence::KnownAbsent,
            },
        });
    }
    let assets = NativeCurrentRoleAssets::from_observation(&NativeCurrentAssetObservation {
        scope,
        complete_main_and_worn: true,
        complete_position_locks: true,
        gold: Some(0),
        bag_expansion: 0,
        next_instance: t.projected_starter().next_instance(),
        stacks: &[],
        gear: &gear,
        locks: &[],
    })
    .map_err(|_| E::Assets)?;
    if !assets.all_closed_fields_known() {
        return Err(E::Assets);
    }
    Ok(assets)
}
fn push_u32(b: &mut Vec<u8>, v: u32) {
    b.extend_from_slice(&v.to_le_bytes());
}
fn event_bytes(
    t: &StoryTranscriptProjection,
    input: &ObservedCombatHistory,
) -> Result<(StoryTranscriptProjection, Vec<u8>), E> {
    let mut b = Vec::new();
    let after = match input {
        ObservedCombatHistory::Load(load) => {
            b.push(0);
            push_u32(&mut b, load.visit.map);
            t.plan_room(t.stamp(), NativeJob9StoryObservedEvent::Loaded(*load))
                .map_err(|_| E::Transcript)?
        }
        ObservedCombatHistory::Move(move_event) => {
            b.push(1);
            push_u32(&mut b, move_event.to_map);
            t.plan_room(t.stamp(), NativeJob9StoryObservedEvent::Move(*move_event))
                .map_err(|_| E::Transcript)?
        }
        ObservedCombatHistory::Death {
            observation,
            facts,
            ground,
            samples,
        } => {
            if *facts != CLOSED || *ground != ground_facts(t) || samples.len() > 16 {
                return Err(E::Ground);
            }
            let roll = plan_native_dgn3_ground_roll(
                room(t),
                observed_actor(*observation),
                *ground,
                samples,
            )
            .map_err(|_| E::Ground)?;
            b.push(2);
            b.extend_from_slice(&observation.placement.to_le_bytes());
            push_u32(&mut b, observation.template);
            b.push(samples.len() as u8);
            for sample in samples {
                b.extend_from_slice(&sample.to_le_bytes());
            }
            t.plan_death(t.stamp(), *observation, *facts, Some(&roll))
                .map_err(|_| E::Transcript)?
                .after()
                .clone()
        }
        ObservedCombatHistory::Wear {
            observation,
            facts,
            outcome,
        } => {
            if *facts != CLOSED {
                return Err(E::Transcript);
            }
            b.push(3);
            b.extend_from_slice(&observation.placement.to_le_bytes());
            push_u32(&mut b, observation.template);
            let (status, draw) = match outcome {
                ObservedStoryWear::KnownCommitted(d) => (0, d),
                ObservedStoryWear::KnownNoChange(d) => (1, d),
                ObservedStoryWear::KnownRolledBack(d) => (2, d),
            };
            b.extend([
                status,
                draw.weapon,
                draw.armor,
                draw.armor_part.unwrap_or(255),
            ]);
            t.plan_wear(t.stamp(), *observation, *facts, *outcome)
                .map_err(|_| E::Transcript)?
        }
    };
    // Canonical histories only contain newly observed events; no replay.
    if after.records().len() != t.records().len() + 1 {
        return Err(E::Transcript);
    }
    Ok((after, b))
}
struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], E> {
        let end = self.at.checked_add(n).ok_or(E::Overflow)?;
        let v = self.bytes.get(self.at..end).ok_or(E::InvalidPayload)?;
        self.at = end;
        Ok(v)
    }
    fn u8(&mut self) -> Result<u8, E> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, E> {
        Ok(u16::from_le_bytes(
            self.take(2)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, E> {
        Ok(u32::from_le_bytes(
            self.take(4)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, E> {
        Ok(u64::from_le_bytes(
            self.take(8)?.try_into().map_err(|_| E::InvalidPayload)?,
        ))
    }
    fn blob(&mut self) -> Result<&'a [u8], E> {
        let n = self.u32()? as usize;
        self.take(n)
    }
    fn done(&self) -> bool {
        self.at == self.bytes.len()
    }
}
fn decode_event(
    c: &mut Cursor<'_>,
    t: &StoryTranscriptProjection,
) -> Result<ObservedCombatHistory, E> {
    let visit = t.run().visit();
    match c.u8()? {
        0 => {
            if c.u32()? != visit.map {
                return Err(E::WrongScope);
            }
            Ok(ObservedCombatHistory::Load(LoadObservation {
                visit,
                original_load_confirmed: true,
            }))
        }
        1 => Ok(ObservedCombatHistory::Move(MoveObservation {
            from: visit,
            to_map: c.u32()?,
            original_move_confirmed: true,
        })),
        tag @ (2 | 3) => {
            let observation = CombatObservation {
                visit,
                placement: c.u16()?,
                template: c.u32()?,
                original_death_confirmed: true,
            };
            if tag == 2 {
                let count = usize::from(c.u8()?);
                if count > 16 {
                    return Err(E::Ground);
                }
                let mut samples = Vec::with_capacity(count);
                for _ in 0..count {
                    samples.push(c.u64()?);
                }
                Ok(ObservedCombatHistory::Death {
                    observation,
                    facts: CLOSED,
                    ground: ground_facts(t),
                    samples,
                })
            } else {
                let status = c.u8()?;
                let weapon = c.u8()?;
                let armor = c.u8()?;
                let part = c.u8()?;
                let draw = NativeDgn3WearDraw {
                    weapon,
                    armor,
                    armor_part: (part != 255).then_some(part),
                };
                let outcome = match status {
                    0 => ObservedStoryWear::KnownCommitted(draw),
                    1 => ObservedStoryWear::KnownNoChange(draw),
                    2 => ObservedStoryWear::KnownRolledBack(draw),
                    _ => return Err(E::InvalidPayload),
                };
                Ok(ObservedCombatHistory::Wear {
                    observation,
                    facts: CLOSED,
                    outcome,
                })
            }
        }
        _ => Err(E::InvalidPayload),
    }
}
impl NativePinnedJob9StoryCombatCodec {
    pub fn new(generation: NonZeroU64, profile_id: &str) -> Result<Self, E> {
        Ok(Self {
            generation,
            paid: NativePinnedJob9StoryEntryCodec::new(generation, profile_id)
                .map_err(|_| E::Paid)?,
            assets: NativeCurrentRoleAssetsCodec::new(generation),
        })
    }
    fn prepare(
        &self,
        paid_bytes: &[u8],
        identity: &NativePinnedRosterMember,
        entry: &NativeEntryRoleState,
        history: &[ObservedCombatHistory],
    ) -> Result<ValidatedNativePinnedJob9StoryCombat, E> {
        if history.len() > MAX_RECORDS {
            return Err(E::InvalidPayload);
        }
        let paid = self
            .paid
            .decode(paid_bytes, identity, 26)
            .map_err(|_| E::Paid)?;
        let mut transcript =
            StoryTranscriptProjection::from_paid(&paid, entry).map_err(|_| E::Transcript)?;
        let mut history_bytes = vec![history.len() as u8];
        for event in history {
            let (next, record) = event_bytes(&transcript, event)?;
            history_bytes.extend(record);
            transcript = next;
        }
        self.finish(paid, paid_bytes, entry, transcript, history_bytes, false)
    }
    fn finish(
        &self,
        paid: ValidatedNativePinnedJob9StoryEntryPayload,
        paid_bytes: &[u8],
        entry: &NativeEntryRoleState,
        transcript: StoryTranscriptProjection,
        history_bytes: Vec<u8>,
        ready: bool,
    ) -> Result<ValidatedNativePinnedJob9StoryCombat, E> {
        if ready && !transcript.complete_observation() {
            return Err(E::NotReady);
        }
        let progression = transcript.run().projected_xp();
        let assets = projected_assets(&transcript, ready)?;
        Ok(ValidatedNativePinnedJob9StoryCombat {
            paid,
            paid_bytes: paid_bytes.to_vec(),
            entry: entry.clone(),
            transcript,
            history_bytes,
            progression,
            assets,
            ready,
        })
    }
    /// A pure candidate from full independently supplied observed history.
    /// Not a new actual role or restored runtime session.
    pub fn prepare_observed(
        &self,
        paid_bytes: &[u8],
        identity: &NativePinnedRosterMember,
        entry: &NativeEntryRoleState,
        history: &[ObservedCombatHistory],
    ) -> Result<PreparedNativePinnedJob9StoryCombat, E> {
        let payload = self.prepare(paid_bytes, identity, entry, history)?;
        let bytes = self.canonical(&payload)?;
        Ok(PreparedNativePinnedJob9StoryCombat { payload, bytes })
    }
    /// Separate ready proposal only; no C46 or actual state write.
    pub fn plan_terminal_ready(
        &self,
        current: &ValidatedNativePinnedJob9StoryCombat,
        observed: TerminalObservation,
    ) -> Result<PreparedNativePinnedJob9StoryCombat, E> {
        if current.ready || !current.transcript.complete_observation() {
            return Err(E::NotReady);
        }
        if self
            .paid
            .decode(&current.paid_bytes, current.identity(), 26)
            .map_err(|_| E::Paid)?
            != current.paid
        {
            return Err(E::WrongScope);
        }
        let role = RoleVersion {
            owner: current.identity().owner,
            character: current.identity().id,
            revision: current.revision(),
        };
        if observed.entered != current.paid.run() || observed.last_story_clear_entry.is_some() {
            return Err(E::WrongScope);
        }
        let result = plan_ready(
            current.transcript.run().run_observation(),
            QuestLedger {
                role,
                current_player_confirmed: true,
                original_character_eligible: true,
                accepted: current.raw_accepted_quests(),
                completed: current.raw_completed_quests(),
                ready: false,
                remaining: 1,
            },
            observed,
        )
        .map_err(|_| E::NotReady)?;
        if result != ReadyCandidate::MaySetReady {
            return Err(E::NotReady);
        }
        let mut payload = current.clone();
        payload.ready = true;
        payload.assets = projected_assets(&payload.transcript, true)?;
        let bytes = self.canonical(&payload)?;
        Ok(PreparedNativePinnedJob9StoryCombat { payload, bytes })
    }
    fn canonical(&self, p: &ValidatedNativePinnedJob9StoryCombat) -> Result<Vec<u8>, E> {
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&2u16.to_le_bytes());
        b.extend_from_slice(&self.generation.get().to_le_bytes());
        b.extend_from_slice(&p.revision().to_le_bytes());
        b.push(u8::from(p.ready));
        b.push(p.progression.level());
        b.extend_from_slice(&p.progression.total_exp().to_le_bytes());
        // Fresh job9 skill projection is a source invariant, checked on
        // every read; the existing historical source holds the exact 22 rows.
        b.extend_from_slice(&p.current_skill_paid_sp().to_le_bytes());
        b.push(u8::try_from(p.current_skills().len()).map_err(|_| E::InvalidPayload)?);
        for skill in p.current_skills() {
            b.extend_from_slice(&skill.id.to_le_bytes());
            b.extend([skill.rank, skill.slot]);
        }
        for q in [p.raw_accepted_quests(), p.raw_completed_quests()] {
            b.push(u8::try_from(q.len()).map_err(|_| E::InvalidPayload)?);
            for id in q {
                push_u32(&mut b, *id);
            }
        }
        let assets = self.assets.encode(&p.assets).map_err(|_| E::Assets)?;
        for bytes in [&p.paid_bytes, &p.history_bytes, &assets] {
            push_u32(
                &mut b,
                u32::try_from(bytes.len()).map_err(|_| E::InvalidPayload)?,
            );
            b.extend_from_slice(bytes);
        }
        if b.len() + 4 > MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES {
            return Err(E::InvalidPayload);
        }
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        Ok(b)
    }
    /// Extract the immutable prior paid witness only. The repository must
    /// then verify actual physical NER2 and decode the whole current row.
    pub fn inspect_historical_paid_witness(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<ValidatedNativePinnedJob9StoryEntryPayload, E> {
        if bytes.len() < 44 || bytes.len() > MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES {
            return Err(E::InvalidPayload);
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(data).to_le_bytes() != checksum {
            return Err(E::InvalidPayload);
        }
        let mut c = Cursor { bytes: data, at: 0 };
        if c.take(4)? != MAGIC || c.u16()? != 2 || c.u64()? != self.generation.get() {
            return Err(E::WrongScope);
        }
        c.u64()?;
        if c.u8()? > 1 {
            return Err(E::InvalidPayload);
        }
        c.u8()?;
        c.u64()?;
        c.u16()?;
        let n = usize::from(c.u8()?);
        if n > 22 {
            return Err(E::InvalidPayload);
        }
        c.take(n * 4)?;
        for _ in 0..2 {
            let n = usize::from(c.u8()?);
            if n > 1 {
                return Err(E::InvalidPayload);
            }
            c.take(n * 4)?;
        }
        let paid = c.blob()?;
        c.blob()?;
        c.blob()?;
        if !c.done() {
            return Err(E::InvalidPayload);
        }
        self.paid.decode(paid, identity, 26).map_err(|_| E::Paid)
    }
    /// Validate the actual current bytes against external identity, version,
    /// exact physical paid entry and deterministic historical observations.
    /// No method to recover an active session from this value.
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        revision: u64,
        entry: &NativeEntryRoleState,
    ) -> Result<ValidatedNativePinnedJob9StoryCombat, E> {
        if bytes.len() < 44 || bytes.len() > MAX_NATIVE_PINNED_JOB9_STORY_COMBAT_BYTES {
            return Err(E::InvalidPayload);
        }
        let (data, checksum) = bytes.split_at(bytes.len() - 4);
        if crc32(data).to_le_bytes() != checksum {
            return Err(E::InvalidPayload);
        }
        let mut c = Cursor { bytes: data, at: 0 };
        if c.take(4)? != MAGIC
            || c.u16()? != 2
            || c.u64()? != self.generation.get()
            || c.u64()? != revision
        {
            return Err(E::WrongScope);
        }
        let ready = match c.u8()? {
            0 => false,
            1 => true,
            _ => return Err(E::InvalidPayload),
        };
        let level = c.u8()?;
        let exp = c.u64()?;
        let paid_sp = c.u16()?;
        let n = usize::from(c.u8()?);
        if n > 22 {
            return Err(E::InvalidPayload);
        }
        let _skills = c.take(n * 4)?;
        let mut quests = [Vec::new(), Vec::new()];
        for q in &mut quests {
            let n = c.u8()?;
            if n > 1 {
                return Err(E::InvalidPayload);
            }
            for _ in 0..n {
                q.push(c.u32()?);
            }
        }
        let paid_bytes = c.blob()?;
        let history_bytes = c.blob()?;
        let asset_bytes = c.blob()?;
        if !c.done() {
            return Err(E::InvalidPayload);
        }
        let paid = self
            .paid
            .decode(paid_bytes, identity, 26)
            .map_err(|_| E::Paid)?;
        let mut transcript =
            StoryTranscriptProjection::from_paid(&paid, entry).map_err(|_| E::Transcript)?;
        let mut h = Cursor {
            bytes: history_bytes,
            at: 0,
        };
        let length = usize::from(h.u8()?);
        if length > MAX_RECORDS {
            return Err(E::InvalidPayload);
        }
        for _ in 0..length {
            let before = h.at;
            let event = decode_event(&mut h, &transcript)?;
            let (next, encoded) = event_bytes(&transcript, &event)?;
            if encoded != history_bytes[before..h.at] {
                return Err(E::InvalidPayload);
            }
            transcript = next;
        }
        if !h.done() {
            return Err(E::InvalidPayload);
        }
        let payload = self.finish(
            paid,
            paid_bytes,
            entry,
            transcript,
            history_bytes.to_vec(),
            ready,
        )?;
        let actual = self
            .assets
            .decode(asset_bytes, payload.assets.scope())
            .map_err(|_| E::Assets)?;
        if actual != payload.assets
            || payload.revision() != revision
            || payload.progression.level() != level
            || payload.progression.total_exp() != exp
            || payload.current_skill_paid_sp() != paid_sp
            || payload.current_skills().len() != n
            || payload.raw_accepted_quests() != quests[0]
            || payload.raw_completed_quests() != quests[1]
        {
            return Err(E::InvalidPayload);
        }
        // Canonical whole-byte comparison also checks each exact skill row.
        if self.canonical(&payload)? != bytes {
            return Err(E::InvalidPayload);
        }
        Ok(payload)
    }
}
