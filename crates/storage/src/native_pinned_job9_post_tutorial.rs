//! NPT2 read-only closed post-tutorial observation. Not a new role revision,
//! persistence, authentication, town arrival, quest acceptance, or reward.
use crate::{
    native_birth_codec::crc32,
    native_pinned_job9_tutorial_codec::{
        MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES, NativePinnedJob9TutorialCodec,
        NativePinnedJob9TutorialCodecError, ValidatedNativePinnedJob9TutorialPayload,
    },
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition,
    native_initial_career::InitialSkill,
    native_job9_tutorial_xp::NativeJob9TutorialScope,
    native_level_progression::OriginalLevelXp,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_equipment::FreshStarterAttributes,
    native_starter_move::NativeStarterMoveState,
    native_tutorial::{TutorialReturn, ordinary_tutorial},
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPT2";
const HEADER_BYTES: usize = 26;
pub const NATIVE_PINNED_JOB9_POST_TUTORIAL_VERSION: u16 = 2;
pub const MAX_NATIVE_PINNED_JOB9_POST_TUTORIAL_BYTES: usize =
    MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES + 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9PostTutorialError {
    Tutorial(NativePinnedJob9TutorialCodecError),
    NotComplete,
    WrongScope,
    StaleRole,
    WrongReturn,
    UnsupportedState,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ChecksumMismatch,
    TooLarge,
    Truncated,
    NonCanonicalPayload,
    CurrentChanged,
}

impl From<NativePinnedJob9TutorialCodecError> for NativePinnedJob9PostTutorialError {
    fn from(error: NativePinnedJob9TutorialCodecError) -> Self {
        Self::Tutorial(error)
    }
}

/// Independently observed trusted host fact for this closed route. Descriptive
/// data only: no reconstructing a real session from an NPT1 payload or C42.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedJob9TutorialReturn {
    pub scope: NativeJob9TutorialScope,
    pub expected_role_revision: u64,
    pub expected_local_revision: u64,
    pub source_dungeon: u32,
    pub source_map: u32,
    pub destination: TutorialReturn,
}

/// Explicit immutable current fields of the known initial post-tutorial
/// role. The historic terminal witness and these fields have distinct
/// meaning; no general mutable current-role encoding or restore is exposed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeJob9PostTutorialCurrentSnapshot {
    revision: u64,
    progression: OriginalLevelXp,
    gold: u32,
    skills: Vec<InitialSkill>,
    paid_sp: u16,
    starter: NativeStarterMoveState,
    raw_accepted: Vec<u32>,
    raw_completed: Vec<u32>,
}

impl NativeJob9PostTutorialCurrentSnapshot {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn progression(&self) -> OriginalLevelXp {
        self.progression
    }

    pub fn gold(&self) -> u32 {
        self.gold
    }

    pub fn skills(&self) -> &[InitialSkill] {
        &self.skills
    }

    pub fn paid_sp(&self) -> u16 {
        self.paid_sp
    }

    pub fn starter(&self) -> &NativeStarterMoveState {
        &self.starter
    }

    pub fn raw_accepted(&self) -> &[u32] {
        &self.raw_accepted
    }

    pub fn raw_completed(&self) -> &[u32] {
        &self.raw_completed
    }
}

/// Read-only observation from exact supplied terminal bytes. It is not a
/// committed role or a sealed repository return receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativePinnedJob9PostTutorialObservation {
    historic_terminal: ValidatedNativePinnedJob9TutorialPayload,
    historic_bytes: Vec<u8>,
    current: NativeJob9PostTutorialCurrentSnapshot,
    observed: TrustedJob9TutorialReturn,
}

impl NativePinnedJob9PostTutorialObservation {
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.historic_terminal.identity()
    }

    pub fn historic_terminal(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.historic_terminal
    }

    pub fn historic_bytes(&self) -> &[u8] {
        &self.historic_bytes
    }

    pub fn current(&self) -> &NativeJob9PostTutorialCurrentSnapshot {
        &self.current
    }

    pub fn observed_return(&self) -> TrustedJob9TutorialReturn {
        self.observed
    }
}

pub struct NativePinnedJob9PostTutorialCodec {
    generation: NonZeroU64,
    tutorial: NativePinnedJob9TutorialCodec,
}

impl NativePinnedJob9PostTutorialCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9PostTutorialError> {
        Ok(Self {
            generation,
            tutorial: NativePinnedJob9TutorialCodec::new(generation, profile_id)?,
        })
    }

    /// Validate only the actual known complete NPT1 state and same-role/
    /// same-run source return tuple. Caller must establish the live session
    /// separately; this does not publish a town change or increment revision.
    pub fn prepare(
        &self,
        terminal_bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        observed: TrustedJob9TutorialReturn,
    ) -> Result<NativePinnedJob9PostTutorialObservation, NativePinnedJob9PostTutorialError> {
        use NativePinnedJob9PostTutorialError as E;
        if observed.scope.realm != expected_identity.realm
            || observed.scope.owner != expected_identity.owner
            || observed.scope.character != expected_identity.id
        {
            return Err(E::WrongScope);
        }
        let terminal = self.tutorial.decode(
            terminal_bytes,
            expected_identity,
            observed.expected_role_revision,
        )?;
        let ledger = terminal.ledger().ok_or(E::NotComplete)?;
        if ledger.scope() != observed.scope {
            return Err(E::WrongScope);
        }
        if ledger.revision() != observed.expected_local_revision {
            return Err(E::StaleRole);
        }
        if !terminal.tutorial_finished() || !ledger.is_complete() {
            return Err(E::NotComplete);
        }
        let route = ordinary_tutorial(9).ok_or(E::UnsupportedState)?;
        if observed.source_dungeon != route.dungeon
            || observed.source_map != route.boss_map
            || ledger
                .loaded_room()
                .is_none_or(|room| room.map != observed.source_map)
            || observed.destination
                != (TutorialReturn {
                    town: 38,
                    area: 0,
                    x: 1677,
                    y: 222,
                    direction: 5,
                })
        {
            return Err(E::WrongReturn);
        }
        // Only the actual C# oracle's closed job9 terminal (16*78) is in
        // scope. NPT1 has no supported gold grant, skill, quest or asset
        // writer in this route; do not apply these bounds to another role.
        let xp = terminal.live_progression();
        if terminal.revision() != 24
            || ledger.revision() != 23
            || ledger.credited_count() != 16
            || xp.level() != 2
            || xp.total_exp() != 1248
            || xp.natural_points().sp != 30
            || xp.natural_points().tp != 0
            || terminal.current_skill_paid_sp() != 0
            || terminal.current_skills().len() != 22
            || terminal.current_skills() != terminal.birth().profile().career().skills()
            || terminal.live_starter().scope().revision != 0
            || terminal.live_starter().instances() != terminal.birth().items().instances()
            || terminal.live_starter().next_instance() != terminal.birth().items().next_instance()
            || !terminal.raw_accepted_quests().is_empty()
            || !terminal.raw_completed_quests().is_empty()
        {
            return Err(E::UnsupportedState);
        }
        let current = NativeJob9PostTutorialCurrentSnapshot {
            revision: terminal.revision(),
            progression: xp,
            // The exact isolated source oracle confirms zero gold before
            // and after C42, with no supported payout inside NPT1.
            gold: 0,
            skills: terminal.current_skills().to_vec(),
            paid_sp: terminal.current_skill_paid_sp(),
            starter: terminal.live_starter().clone(),
            raw_accepted: terminal.raw_accepted_quests().to_vec(),
            raw_completed: terminal.raw_completed_quests().to_vec(),
        };
        Ok(NativePinnedJob9PostTutorialObservation {
            historic_terminal: terminal,
            historic_bytes: terminal_bytes.to_vec(),
            current,
            observed,
        })
    }

    /// Check the actual still-current NPT1 bytes again, with an independent
    /// current host observation. A prior decoded snapshot cannot authorize
    /// a later mutation or substitute a historical role revision.
    pub fn revalidate_current(
        &self,
        terminal_bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        observed: TrustedJob9TutorialReturn,
        pending: &NativePinnedJob9PostTutorialObservation,
    ) -> Result<(), NativePinnedJob9PostTutorialError> {
        if terminal_bytes != pending.historic_bytes()
            || &self.prepare(terminal_bytes, expected_identity, observed)? != pending
        {
            return Err(NativePinnedJob9PostTutorialError::CurrentChanged);
        }
        Ok(())
    }

    /// Canonical internal observation bytes, never a current-role DB payload.
    /// All current snapshot fields are explicitly encoded and revalidated,
    /// even though this first observed transition leaves them unchanged.
    pub fn encode(
        &self,
        observation: &NativePinnedJob9PostTutorialObservation,
    ) -> Result<Vec<u8>, NativePinnedJob9PostTutorialError> {
        use NativePinnedJob9PostTutorialError as E;
        self.revalidate_current(
            observation.historic_bytes(),
            observation.identity(),
            observation.observed_return(),
            observation,
        )?;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&NATIVE_PINNED_JOB9_POST_TUTORIAL_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        bytes.extend_from_slice(&observation.current().revision().to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(observation.historic_bytes().len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(observation.historic_bytes());
        let observed = observation.observed_return();
        for value in [
            observed.scope.realm.get(),
            observed.scope.owner.get(),
            observed.scope.character.get(),
            observed.scope.run.get(),
            observed.expected_local_revision,
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&observed.source_dungeon.to_le_bytes());
        bytes.extend_from_slice(&observed.source_map.to_le_bytes());
        bytes.extend_from_slice(&observed.destination.town.to_le_bytes());
        bytes.push(observed.destination.area);
        bytes.extend_from_slice(&observed.destination.x.to_le_bytes());
        bytes.extend_from_slice(&observed.destination.y.to_le_bytes());
        bytes.push(observed.destination.direction);

        let current = observation.current();
        bytes.push(current.progression().level());
        bytes.extend_from_slice(&current.progression().total_exp().to_le_bytes());
        bytes.extend_from_slice(&current.gold().to_le_bytes());
        bytes.extend_from_slice(&current.paid_sp().to_le_bytes());
        bytes.push(u8::try_from(current.skills().len()).map_err(|_| E::UnsupportedState)?);
        for skill in current.skills() {
            bytes.extend_from_slice(&skill.id.to_le_bytes());
            bytes.extend([skill.rank, skill.slot]);
        }
        let starter = current.starter();
        bytes.extend_from_slice(&starter.scope().revision.to_le_bytes());
        bytes.extend_from_slice(&starter.next_instance().get().to_le_bytes());
        bytes.push(u8::try_from(starter.instances().len()).map_err(|_| E::UnsupportedState)?);
        for item in starter.instances() {
            bytes.extend_from_slice(&item.local_id.get().to_le_bytes());
            bytes.extend_from_slice(&item.item.get().to_le_bytes());
            let BirthEquipmentPosition::Worn(slot) = item.position else {
                return Err(E::UnsupportedState);
            };
            bytes.push(slot.internal_slot());
            bytes.push(item.quantity);
            bytes.extend_from_slice(&item.current_durability.to_le_bytes());
            let attributes = match item.attributes {
                FreshStarterAttributes::NoExplicitRecords => 0,
            };
            bytes.extend([attributes, u8::from(item.locked)]);
        }
        // No carried inventory/materials/empty-position locks or raw tasks
        // are supported in this exact observation. Explicit counts, not an
        // absent field interpreted as empty in an unknown future role.
        bytes.extend_from_slice(&[0; 6]);
        for quests in [current.raw_accepted(), current.raw_completed()] {
            bytes.extend_from_slice(
                &u16::try_from(quests.len())
                    .map_err(|_| E::UnsupportedState)?
                    .to_le_bytes(),
            );
            for quest in quests {
                bytes.extend_from_slice(&quest.to_le_bytes());
            }
        }
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        if bytes.len() > MAX_NATIVE_PINNED_JOB9_POST_TUTORIAL_BYTES {
            return Err(E::TooLarge);
        }
        Ok(bytes)
    }

    /// Decode only against independent identity and exact expected trusted
    /// observation, not a run/return inferred from bytes. Canonical equality
    /// rejects any changed current facts, extra fields or trailing bytes.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_observation: TrustedJob9TutorialReturn,
    ) -> Result<NativePinnedJob9PostTutorialObservation, NativePinnedJob9PostTutorialError> {
        use NativePinnedJob9PostTutorialError as E;
        if bytes.len() > MAX_NATIVE_PINNED_JOB9_POST_TUTORIAL_BYTES {
            return Err(E::TooLarge);
        }
        let end = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(end);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        let header = body.get(..HEADER_BYTES).ok_or(E::Truncated)?;
        if &header[..4] != MAGIC {
            return Err(E::InvalidMagic);
        }
        if u16::from_le_bytes([header[4], header[5]]) != NATIVE_PINNED_JOB9_POST_TUTORIAL_VERSION {
            return Err(E::UnsupportedVersion);
        }
        if u64::from_le_bytes(header[6..14].try_into().map_err(|_| E::Truncated)?)
            != self.generation.get()
        {
            return Err(E::RulesMismatch);
        }
        if u64::from_le_bytes(header[14..22].try_into().map_err(|_| E::Truncated)?)
            != expected_observation.expected_role_revision
        {
            return Err(E::StaleRole);
        }
        let history_len = usize::try_from(u32::from_le_bytes(
            header[22..26].try_into().map_err(|_| E::Truncated)?,
        ))
        .map_err(|_| E::TooLarge)?;
        if history_len > MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES {
            return Err(E::TooLarge);
        }
        let historic = body
            .get(HEADER_BYTES..HEADER_BYTES + history_len)
            .ok_or(E::Truncated)?;
        let observed = self.prepare(historic, expected_identity, expected_observation)?;
        if self.encode(&observed)? != bytes {
            return Err(E::NonCanonicalPayload);
        }
        Ok(observed)
    }
}
