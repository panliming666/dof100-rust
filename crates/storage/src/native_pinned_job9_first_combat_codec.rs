//! NPD1 closed same-role first ordinary DGN3 combat state. Internal codec,
//! not original wire, actual authentication, combat authority or a receipt.
//! Historical NPQ2 admission is immutable; only the new live fields are
//! current. The physical entry ledger remains the sole fatigue authority.
use crate::{
    native_birth_codec::crc32,
    native_job9_story_run_xp_candidate::{
        NativeJob9StoryDeathFacts, NativeJob9StoryObservedEvent, NativeJob9StoryRunCandidateError,
        NativeJob9StoryRunXpCandidate,
    },
    native_pinned_job9_story_entry_codec::{
        MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES, NativePinnedJob9StoryEntryCodec,
        NativePinnedJob9StoryEntryError, ValidatedNativePinnedJob9StoryEntryPayload,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition,
    native_dgn3_ground_roll::NativeDgn3GroundRollCandidate,
    native_dgn3_starter_wear::{NativeDgn3WearDraw, NativeDgn3WearRequest, NativeDgn3WearScope},
    native_early_story3145::{
        ActorObservation, CurrentRoomObservation, DUNGEON, FIRST_MAP, MAZE, QUEST, route,
    },
    native_early_story3145_run::{CombatObservation, LoadObservation},
    native_entry_state::NativeEntryRoleState,
    native_initial_career::InitialSkill,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::FreshStarterAttributes,
    native_starter_move::NativeStarterMoveState,
    native_story::RoomPhase,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPD1";
const HEADER: usize = 38;
pub const MAX_NATIVE_PINNED_JOB9_FIRST_COMBAT_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_STORY_ENTRY_BYTES + 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativeJob9FirstCombatPhase {
    Paid,
    XpCommitted,
    WearCommitted,
}

/// Explicit independently observed closed synthetic source effects. No
/// client boolean or caller-supplied quantity is authorization. The future
/// actual host must establish all of these under its current role/account
/// and activity authority before executing even this closed first kill.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct NativeJob9FirstCombatFacts {
    pub death: NativeJob9StoryDeathFacts,
    pub activity_side_effects_possible: Option<bool>,
    pub adventure_refresh_due: Option<bool>,
    pub festival_refresh_due: Option<bool>,
    pub pending_account_callback: Option<bool>,
    pub pet_or_other_quest_side_effects_possible: Option<bool>,
    pub repair_contract_active: Option<bool>,
    pub broken_equipment: Option<bool>,
    pub special_run_active: Option<bool>,
}

impl NativeJob9FirstCombatFacts {
    fn closed(self) -> bool {
        self.death == no_bonus()
            && [
                self.activity_side_effects_possible,
                self.adventure_refresh_due,
                self.festival_refresh_due,
                self.pending_account_callback,
                self.pet_or_other_quest_side_effects_possible,
                self.repair_contract_active,
                self.broken_equipment,
                self.special_run_active,
            ]
            .iter()
            .all(|fact| *fact == Some(false))
    }
}

fn no_bonus() -> NativeJob9StoryDeathFacts {
    NativeJob9StoryDeathFacts {
        opal_active: Some(false),
        growth_contract_active: Some(false),
        settlement_started: Some(false),
        settlement_published: Some(false),
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9FirstCombatError {
    Paid(NativePinnedJob9StoryEntryError),
    Run(NativeJob9StoryRunCandidateError),
    WrongScope,
    WrongPhase,
    UnsupportedSource,
    UnknownEffects,
    GroundMismatch,
    Wear,
    InvalidPayload,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9FirstCombatPayload {
    paid: ValidatedNativePinnedJob9StoryEntryPayload,
    paid_bytes: Vec<u8>,
    // Validated external physical entry record; not independently encoded as
    // current fatigue. It is also checked against the immutable paid witness.
    entry: NativeEntryRoleState,
    progression: OriginalLevelXp,
    starter: NativeStarterMoveState,
    phase: NativeJob9FirstCombatPhase,
    wear_draw: Option<NativeDgn3WearDraw>,
}

impl ValidatedNativePinnedJob9FirstCombatPayload {
    pub fn paid_witness(&self) -> &ValidatedNativePinnedJob9StoryEntryPayload {
        &self.paid
    }

    pub fn paid_entry_witness(&self) -> &NativeEntryRoleState {
        &self.entry
    }

    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.paid.identity()
    }

    pub fn phase(&self) -> NativeJob9FirstCombatPhase {
        self.phase
    }

    pub fn revision(&self) -> u64 {
        match self.phase {
            NativeJob9FirstCombatPhase::Paid => 26,
            NativeJob9FirstCombatPhase::XpCommitted => 27,
            NativeJob9FirstCombatPhase::WearCommitted => 28,
        }
    }

    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }

    pub fn live_starter(&self) -> &NativeStarterMoveState {
        &self.starter
    }

    pub fn current_skills(&self) -> &[InitialSkill] {
        self.paid.quest().current_skills()
    }

    pub fn current_skill_paid_sp(&self) -> u16 {
        self.paid.quest().current_skill_paid_sp()
    }

    pub fn live_gold(&self) -> u32 {
        self.paid.quest().live_gold()
    }

    pub fn raw_accepted_quests(&self) -> &[u32] {
        self.paid.quest().raw_accepted_quests()
    }

    pub fn raw_completed_quests(&self) -> &[u32] {
        self.paid.quest().raw_completed_quests()
    }

    pub fn quest_ready(&self) -> bool {
        self.paid.quest().quest_ready()
    }
}

/// Pure checked XP candidate and next descriptive observer; no actual commit
/// or ground spawn. Future host applies it only after validating the actual
/// independent same-event ground plan.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedJob9FirstXp {
    before: ValidatedNativePinnedJob9FirstCombatPayload,
    after: ValidatedNativePinnedJob9FirstCombatPayload,
    before_bytes: Vec<u8>,
    after_bytes: Vec<u8>,
    after_run: NativeJob9StoryRunXpCandidate,
    progression: LevelProgressionPlan,
}

impl PendingNativePinnedJob9FirstXp {
    pub fn before(&self) -> &ValidatedNativePinnedJob9FirstCombatPayload {
        &self.before
    }

    pub fn after(&self) -> &ValidatedNativePinnedJob9FirstCombatPayload {
        &self.after
    }

    pub fn before_bytes(&self) -> &[u8] {
        &self.before_bytes
    }

    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }

    pub fn after_run(&self) -> &NativeJob9StoryRunXpCandidate {
        &self.after_run
    }

    pub fn progression(&self) -> &LevelProgressionPlan {
        &self.progression
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedJob9FirstWear {
    before: ValidatedNativePinnedJob9FirstCombatPayload,
    after: ValidatedNativePinnedJob9FirstCombatPayload,
    before_bytes: Vec<u8>,
    after_bytes: Vec<u8>,
}

impl PendingNativePinnedJob9FirstWear {
    pub fn before(&self) -> &ValidatedNativePinnedJob9FirstCombatPayload {
        &self.before
    }

    pub fn after(&self) -> &ValidatedNativePinnedJob9FirstCombatPayload {
        &self.after
    }

    pub fn before_bytes(&self) -> &[u8] {
        &self.before_bytes
    }

    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }

    pub fn changes_state(&self) -> bool {
        self.before != self.after
    }
}

pub struct NativePinnedJob9FirstCombatCodec {
    generation: NonZeroU64,
    paid: NativePinnedJob9StoryEntryCodec,
}

impl NativePinnedJob9FirstCombatCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9FirstCombatError> {
        Ok(Self {
            generation,
            paid: NativePinnedJob9StoryEntryCodec::new(generation, profile_id)
                .map_err(NativePinnedJob9FirstCombatError::Paid)?,
        })
    }

    fn base(
        &self,
        paid_bytes: &[u8],
        identity: &NativePinnedRosterMember,
        entry: &NativeEntryRoleState,
    ) -> Result<ValidatedNativePinnedJob9FirstCombatPayload, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        let paid = self
            .paid
            .decode(paid_bytes, identity, 26)
            .map_err(E::Paid)?;
        // Reuse the exact validated NPQ2 and physical paid entry contract.
        NativeJob9StoryRunXpCandidate::new(&paid, entry).map_err(E::Run)?;
        let career = paid.quest().birth().profile().career();
        if (career.job(), career.branch()) != (9, 0)
            || paid.quest().current_skills().len() != 22
            || paid.quest().current_skill_paid_sp() != 0
            || paid.quest().live_starter().scope().revision != 0
            || paid.quest().live_starter().instances() != paid.quest().birth().items().instances()
            || paid.quest().live_gold() != 0
            || paid.quest().quest_ready()
        {
            return Err(E::UnsupportedSource);
        }
        Ok(ValidatedNativePinnedJob9FirstCombatPayload {
            progression: paid.quest().live_progression(),
            starter: paid.quest().live_starter().clone(),
            paid,
            paid_bytes: paid_bytes.to_vec(),
            entry: entry.clone(),
            phase: NativeJob9FirstCombatPhase::Paid,
            wear_draw: None,
        })
    }

    /// Prepare an internal role payload from canonical actual paid-witness
    /// bytes and independently validated physical entry state. No new write.
    pub fn prepare_paid(
        &self,
        paid_bytes: &[u8],
        paid: &ValidatedNativePinnedJob9StoryEntryPayload,
        entry: &NativeEntryRoleState,
    ) -> Result<
        (ValidatedNativePinnedJob9FirstCombatPayload, Vec<u8>),
        NativePinnedJob9FirstCombatError,
    > {
        let result = self.base(paid_bytes, paid.identity(), entry)?;
        if result.paid_witness() != paid {
            return Err(NativePinnedJob9FirstCombatError::WrongScope);
        }
        let bytes = self.canonical(&result)?;
        Ok((result, bytes))
    }

    fn check_selection(
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        selection: NativePinnedLiveSelection,
    ) -> Result<(), NativePinnedJob9FirstCombatError> {
        let id = current.identity();
        if (
            selection.realm,
            selection.owner,
            selection.character,
            selection.expected_role_revision,
        ) != (id.realm, id.owner, id.id, current.revision())
        {
            return Err(NativePinnedJob9FirstCombatError::WrongScope);
        }
        Ok(())
    }

    fn check_current(
        &self,
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
    ) -> Result<(), NativePinnedJob9FirstCombatError> {
        let bytes = self.canonical(current)?;
        let checked = self.decode(
            &bytes,
            current.identity(),
            current.revision(),
            current.paid_entry_witness(),
        )?;
        if &checked != current {
            return Err(NativePinnedJob9FirstCombatError::WrongScope);
        }
        Ok(())
    }

    fn check_run(
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        run: &NativeJob9StoryRunXpCandidate,
        after: bool,
    ) -> Result<(), NativePinnedJob9FirstCombatError> {
        if run.paid_witness() != current.paid_witness()
            || run.paid_entry_witness() != current.paid_entry_witness()
            || run.visit().map != FIRST_MAP
            || run.visit().ordinal != 0
            || !run.loaded()
            || run.scope().observation_revision != if after { 2 } else { 1 }
            || run.projected_xp() != current.live_progression()
        {
            return Err(NativePinnedJob9FirstCombatError::WrongScope);
        }
        for room in route(QUEST, DUNGEON, MAZE)
            .ok_or(NativePinnedJob9FirstCombatError::UnsupportedSource)?
        {
            let expected: &[u16] = if after && room.map == FIRST_MAP {
                &[402]
            } else {
                &[]
            };
            if !run
                .observed_placements(room.map)
                .eq(expected.iter().copied())
            {
                return Err(NativePinnedJob9FirstCombatError::WrongScope);
            }
        }
        Ok(())
    }

    fn room(run: &NativeJob9StoryRunXpCandidate) -> CurrentRoomObservation {
        CurrentRoomObservation {
            entry: run.visit().entry,
            quest: QUEST,
            dungeon: DUNGEON,
            maze: MAZE,
            map: FIRST_MAP,
            phase: RoomPhase::Loaded,
            selected: true,
            ordinary_story: true,
            active_eligible_quest: true,
            completed_quest: false,
        }
    }

    fn actor(run: &NativeJob9StoryRunXpCandidate) -> ActorObservation {
        ActorObservation {
            entry: run.visit().entry,
            map: FIRST_MAP,
            placement: 402,
            template: 1,
        }
    }

    fn xp_candidate(
        &self,
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        run: &NativeJob9StoryRunXpCandidate,
        observation: CombatObservation,
    ) -> Result<PendingNativePinnedJob9FirstXp, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        if current.phase != NativeJob9FirstCombatPhase::Paid {
            return Err(E::WrongPhase);
        }
        Self::check_run(current, run, false)?;
        if observation.visit != run.visit()
            || observation.placement != 402
            || observation.template != 1
            || !observation.original_death_confirmed
        {
            return Err(E::UnsupportedSource);
        }
        let candidate = run
            .plan_event(
                run.scope(),
                NativeJob9StoryObservedEvent::Death {
                    observation,
                    facts: no_bonus(),
                },
            )
            .map_err(E::Run)?;
        let progression = *candidate.xp_projection().ok_or(E::UnsupportedSource)?;
        if progression.before != current.progression
            || progression.applied_character_exp != 208
            || progression.after.total_exp() != 1456
            || progression.after.level() != 2
            || progression.before.level() != 2
        {
            return Err(E::UnsupportedSource);
        }
        let mut after = current.clone();
        after.progression = progression.after;
        after.phase = NativeJob9FirstCombatPhase::XpCommitted;
        Self::check_run(&after, candidate.after(), true)?;
        Ok(PendingNativePinnedJob9FirstXp {
            before: current.clone(),
            before_bytes: self.canonical(current)?,
            after_bytes: self.canonical(&after)?,
            after,
            after_run: candidate.after().clone(),
            progression,
        })
    }

    /// Same exact current first loaded room, no earlier deaths, independent
    /// source modifiers and source-ground candidate. No RNG is generated and
    /// no ground item is credited or restored by this codec.
    pub fn plan_first_xp(
        &self,
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        selection: NativePinnedLiveSelection,
        run: &NativeJob9StoryRunXpCandidate,
        observation: CombatObservation,
        facts: NativeJob9FirstCombatFacts,
        ground: &NativeDgn3GroundRollCandidate,
    ) -> Result<PendingNativePinnedJob9FirstXp, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        Self::check_selection(current, selection)?;
        self.check_current(current)?;
        if !facts.closed() {
            return Err(E::UnknownEffects);
        }
        if ground.current() != Self::room(run)
            || ground.source() != Self::actor(run)
            || ground.facts().character_level != Some(2)
        {
            return Err(E::GroundMismatch);
        }
        self.xp_candidate(current, run, observation)
    }

    fn wear_candidate(
        &self,
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        after_run: &NativeJob9StoryRunXpCandidate,
        draw: NativeDgn3WearDraw,
    ) -> Result<PendingNativePinnedJob9FirstWear, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        if current.phase != NativeJob9FirstCombatPhase::XpCommitted {
            return Err(E::WrongPhase);
        }
        Self::check_run(current, after_run, true)?;
        let mut after = current.clone();
        after
            .starter
            .apply_dgn3_first_wear(NativeDgn3WearRequest {
                scope: NativeDgn3WearScope {
                    role_revision: current.revision(),
                    assets: current.starter.scope(),
                },
                room: Self::room(after_run),
                actor: Self::actor(after_run),
                first_confirmed_actor_death: Some(true),
                preceding_room_deaths: Some(0),
                scene_removal: Some(false),
                alive: Some(true),
                settlement_started: Some(false),
                settlement_published: Some(false),
                acceleration_active: Some(false),
                draw: Some(draw),
            })
            .map_err(|_| E::Wear)?;
        if after.starter != current.starter {
            if after.starter.scope().revision != 1 {
                return Err(E::Wear);
            }
            after.phase = NativeJob9FirstCombatPhase::WearCommitted;
            after.wear_draw = Some(draw);
        }
        Ok(PendingNativePinnedJob9FirstWear {
            before: current.clone(),
            before_bytes: self.canonical(current)?,
            after_bytes: self.canonical(&after)?,
            after,
        })
    }

    /// Independent wear proposal AFTER the observed XP commit, with the
    /// same actual session observer and a new independently observed draw.
    /// A draw with no changes has no new role or asset revision. Its private
    /// host session must record that the attempt was consumed; no retries
    /// from an old or decoded role are authorized here.
    pub fn plan_first_wear(
        &self,
        current: &ValidatedNativePinnedJob9FirstCombatPayload,
        selection: NativePinnedLiveSelection,
        after_run: &NativeJob9StoryRunXpCandidate,
        facts: NativeJob9FirstCombatFacts,
        draw: NativeDgn3WearDraw,
    ) -> Result<PendingNativePinnedJob9FirstWear, NativePinnedJob9FirstCombatError> {
        Self::check_selection(current, selection)?;
        if !facts.closed() {
            return Err(NativePinnedJob9FirstCombatError::UnknownEffects);
        }
        self.wear_candidate(current, after_run, draw)
    }

    fn canonical(
        &self,
        p: &ValidatedNativePinnedJob9FirstCombatPayload,
    ) -> Result<Vec<u8>, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        let mut b = Vec::new();
        b.extend_from_slice(MAGIC);
        b.extend_from_slice(&1u16.to_le_bytes());
        b.extend_from_slice(&self.generation.get().to_le_bytes());
        b.extend_from_slice(&p.revision().to_le_bytes());
        b.push(match p.phase {
            NativeJob9FirstCombatPhase::Paid => 0,
            NativeJob9FirstCombatPhase::XpCommitted => 1,
            NativeJob9FirstCombatPhase::WearCommitted => 2,
        });
        b.extend_from_slice(&p.starter.scope().revision.to_le_bytes());
        b.extend(p.wear_draw.map_or([255; 3], |draw| {
            [draw.weapon, draw.armor, draw.armor_part.unwrap_or(255)]
        }));
        b.extend_from_slice(
            &u32::try_from(p.paid_bytes.len())
                .map_err(|_| E::InvalidPayload)?
                .to_le_bytes(),
        );
        b.extend_from_slice(&p.paid_bytes);
        b.push(p.progression.level());
        b.extend_from_slice(&p.progression.total_exp().to_le_bytes());
        b.extend_from_slice(&p.live_gold().to_le_bytes());
        b.extend_from_slice(&p.current_skill_paid_sp().to_le_bytes());
        b.push(u8::try_from(p.current_skills().len()).map_err(|_| E::InvalidPayload)?);
        for skill in p.current_skills() {
            b.extend_from_slice(&skill.id.to_le_bytes());
            b.extend([skill.rank, skill.slot]);
        }
        b.extend_from_slice(&p.starter.next_instance().get().to_le_bytes());
        b.push(u8::try_from(p.starter.instances().len()).map_err(|_| E::InvalidPayload)?);
        for row in p.starter.instances() {
            b.extend_from_slice(&row.local_id.get().to_le_bytes());
            b.extend_from_slice(&row.item.get().to_le_bytes());
            let BirthEquipmentPosition::Worn(slot) = row.position else {
                return Err(E::InvalidPayload);
            };
            b.extend([slot.internal_slot(), row.quantity]);
            b.extend_from_slice(&row.current_durability.to_le_bytes());
            b.extend([
                match row.attributes {
                    FreshStarterAttributes::NoExplicitRecords => 0,
                },
                u8::from(row.locked),
            ]);
        }
        b.extend_from_slice(&[0; 6]); // closed carried/material/empty-lock counts
        for quests in [p.raw_accepted_quests(), p.raw_completed_quests()] {
            b.extend_from_slice(
                &u16::try_from(quests.len())
                    .map_err(|_| E::InvalidPayload)?
                    .to_le_bytes(),
            );
            for quest in quests {
                b.extend_from_slice(&quest.to_le_bytes());
            }
        }
        b.push(u8::from(p.quest_ready()));
        b.extend_from_slice(&crc32(&b).to_le_bytes());
        if b.len() > MAX_NATIVE_PINNED_JOB9_FIRST_COMBAT_BYTES {
            return Err(E::InvalidPayload);
        }
        Ok(b)
    }

    /// Inspect only the nested canonical NPQ2 paid witness. This is not a
    /// current role decode or actual entry proof. The SQL full-row scanner
    /// independently validates its physical NER2 entry against this witness
    /// before exposing any current role.
    pub fn inspect_historical_paid_witness(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
    ) -> Result<ValidatedNativePinnedJob9StoryEntryPayload, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        if bytes.len() < HEADER + 4
            || bytes.len() > MAX_NATIVE_PINNED_JOB9_FIRST_COMBAT_BYTES
            || &bytes[..4] != MAGIC
        {
            return Err(E::InvalidPayload);
        }
        let n =
            u32::from_le_bytes(bytes[34..38].try_into().map_err(|_| E::InvalidPayload)?) as usize;
        let end = HEADER.checked_add(n).ok_or(E::InvalidPayload)?;
        if end.checked_add(4).ok_or(E::InvalidPayload)? > bytes.len() {
            return Err(E::InvalidPayload);
        }
        self.paid
            .decode(
                bytes.get(HEADER..end).ok_or(E::InvalidPayload)?,
                identity,
                26,
            )
            .map_err(E::Paid)
    }

    /// Decode exact current values by bounded deterministic source replay of
    /// one historical first actor and, only if present, one positive wear.
    /// This validation does NOT restore a live observer, session, ground
    /// rows, actual commit receipt or permission to resume after restart.
    pub fn decode(
        &self,
        bytes: &[u8],
        identity: &NativePinnedRosterMember,
        revision: u64,
        entry: &NativeEntryRoleState,
    ) -> Result<ValidatedNativePinnedJob9FirstCombatPayload, NativePinnedJob9FirstCombatError> {
        use NativePinnedJob9FirstCombatError as E;
        if bytes.len() < HEADER + 4
            || bytes.len() > MAX_NATIVE_PINNED_JOB9_FIRST_COMBAT_BYTES
            || &bytes[..4] != MAGIC
            || !matches!(revision, 26..=28)
        {
            return Err(E::InvalidPayload);
        }
        let n =
            u32::from_le_bytes(bytes[34..38].try_into().map_err(|_| E::InvalidPayload)?) as usize;
        let end = HEADER.checked_add(n).ok_or(E::InvalidPayload)?;
        if end.checked_add(4).ok_or(E::InvalidPayload)? > bytes.len() {
            return Err(E::InvalidPayload);
        }
        let initial = self.base(
            bytes.get(HEADER..end).ok_or(E::InvalidPayload)?,
            identity,
            entry,
        )?;
        let phase = bytes[22];
        let payload = if phase == 0 {
            initial
        } else if phase == 1 || phase == 2 {
            // Reconstruct only the closed internal historical representation.
            let run = NativeJob9StoryRunXpCandidate::new(initial.paid_witness(), entry)
                .map_err(E::Run)?;
            let load = run
                .plan_event(
                    run.scope(),
                    NativeJob9StoryObservedEvent::Loaded(LoadObservation {
                        visit: run.visit(),
                        original_load_confirmed: true,
                    }),
                )
                .map_err(E::Run)?;
            let loaded = load.after();
            let xp = self.xp_candidate(
                &initial,
                loaded,
                CombatObservation {
                    visit: loaded.visit(),
                    placement: 402,
                    template: 1,
                    original_death_confirmed: true,
                },
            )?;
            if phase == 1 {
                xp.after
            } else {
                let draw = NativeDgn3WearDraw {
                    weapon: bytes[31],
                    armor: bytes[32],
                    armor_part: (bytes[33] != 255).then_some(bytes[33]),
                };
                let wear = self.wear_candidate(&xp.after, &xp.after_run, draw)?;
                if !wear.changes_state() {
                    return Err(E::InvalidPayload);
                }
                wear.after
            }
        } else {
            return Err(E::InvalidPayload);
        };
        if payload.revision() != revision || self.canonical(&payload)? != bytes {
            return Err(E::InvalidPayload);
        }
        Ok(payload)
    }
}
