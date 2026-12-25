//! NPT1: closed job9 tutorial progression, not a committed role or combat authority.
//! NPB1 birth remains immutable; the internal NPL1 projection is not a live-role receipt.
use super::{
    MAX_NATIVE_PINNED_LIVE_BYTES, NativePinnedLiveCodec, NativePinnedLiveCodecError,
    NativePinnedLiveSelection, ValidatedNativePinnedLivePayload,
};
use crate::{
    memory_native_birth::NativePinnedCommittedRoleRecord, native_birth_codec::crc32,
    native_pinned_birth_codec::ValidatedNativePinnedBirthPayload,
};
use dof100_domain::{
    native_initial_career::InitialSkill,
    native_job9_tutorial_xp::{
        NATIVE_JOB9_TUTORIAL_LEDGER_BYTES, NativeJob9TutorialCompletion, NativeJob9TutorialScope,
        NativeJob9TutorialXpError, NativeJob9TutorialXpLedger, TrustedJob9TutorialDeath,
    },
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp},
    native_pinned_birth_candidate::NativePinnedBirthCandidate,
    native_pinned_roster::NativePinnedRosterMember,
    native_starter_move::NativeStarterMoveState,
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPT1";
const HEADER_BYTES: usize = 36;
pub const NATIVE_PINNED_JOB9_TUTORIAL_CODEC_VERSION: u16 = 1;
pub const MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES: usize =
    HEADER_BYTES + NATIVE_JOB9_TUTORIAL_LEDGER_BYTES + MAX_NATIVE_PINNED_LIVE_BYTES + 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9TutorialCodecError {
    Projection(NativePinnedLiveCodecError),
    Ledger(NativeJob9TutorialXpError),
    TooLarge,
    Truncated,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ChecksumMismatch,
    RevisionMismatch,
    UnsupportedState,
    TrailingData,
    NonCanonicalPayload,
}

impl From<NativePinnedLiveCodecError> for NativePinnedJob9TutorialCodecError {
    fn from(error: NativePinnedLiveCodecError) -> Self {
        Self::Projection(error)
    }
}

impl From<NativeJob9TutorialXpError> for NativePinnedJob9TutorialCodecError {
    fn from(error: NativeJob9TutorialXpError) -> Self {
        Self::Ledger(error)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9TutorialTransitionError {
    Codec(NativePinnedJob9TutorialCodecError),
    Ledger(NativeJob9TutorialXpError),
    WrongScope,
    StaleRole,
    RequestMismatch,
    CurrentChanged,
    AlreadyStarted,
    NotStarted,
    RevisionOverflow,
}

impl From<NativePinnedJob9TutorialCodecError> for NativePinnedJob9TutorialTransitionError {
    fn from(error: NativePinnedJob9TutorialCodecError) -> Self {
        Self::Codec(error)
    }
}

impl From<NativeJob9TutorialXpError> for NativePinnedJob9TutorialTransitionError {
    fn from(error: NativeJob9TutorialXpError) -> Self {
        Self::Ledger(error)
    }
}

/// Canonical checked data, not provenance. In particular a decoded run ID cannot
/// authorize a resumed session or reissue an old event after a restart.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedJob9TutorialPayload {
    generation: NonZeroU64,
    revision: u64,
    projection: ValidatedNativePinnedLivePayload,
    projection_bytes: Vec<u8>,
    birth_bytes: Vec<u8>,
    progression: OriginalLevelXp,
    ledger: Option<NativeJob9TutorialXpLedger>,
}

impl ValidatedNativePinnedJob9TutorialPayload {
    pub fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.projection.birth()
    }

    pub fn birth_bytes(&self) -> &[u8] {
        &self.birth_bytes
    }

    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.birth().identity()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }

    pub fn tutorial_finished(&self) -> bool {
        self.projection.tutorial_finished()
    }

    pub fn live_starter(&self) -> &NativeStarterMoveState {
        self.projection.live_starter()
    }

    pub fn current_skills(&self) -> &[InitialSkill] {
        // Original job9 has no additional Lv2 free-skill floor. This version
        // has no paid skill change or other career/awakening transition.
        self.birth().profile().career().skills()
    }

    pub fn current_skill_paid_sp(&self) -> u16 {
        0
    }

    pub fn raw_accepted_quests(&self) -> &[u32] {
        self.projection.raw_accepted_quests()
    }

    pub fn raw_completed_quests(&self) -> &[u32] {
        self.projection.raw_completed_quests()
    }

    pub fn ledger(&self) -> Option<&NativeJob9TutorialXpLedger> {
        self.ledger.as_ref()
    }
}

/// Actual allocation candidate only, not a committed role.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedJob9TutorialBirth {
    birth_bytes: Vec<u8>,
    live_bytes: Vec<u8>,
    payload: ValidatedNativePinnedJob9TutorialPayload,
}

impl PreparedNativePinnedJob9TutorialBirth {
    pub fn birth_bytes(&self) -> &[u8] {
        &self.birth_bytes
    }

    pub fn live_bytes(&self) -> &[u8] {
        &self.live_bytes
    }

    pub fn payload(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.payload
    }
}

/// An independent trusted host must verify these observations. This descriptive
/// input cannot be constructed from a raw packet and treated as combat authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedJob9TutorialLoad {
    pub scope: NativeJob9TutorialScope,
    pub expected_revision: u64,
    pub map: u32,
    pub x: u8,
    pub y: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedJob9TutorialEvent {
    Start(NativeJob9TutorialScope),
    Loaded(TrustedJob9TutorialLoad),
    Death(TrustedJob9TutorialDeath),
}

impl NativePinnedJob9TutorialEvent {
    fn scope(self) -> NativeJob9TutorialScope {
        match self {
            Self::Start(scope) => scope,
            Self::Loaded(load) => load.scope,
            Self::Death(death) => death.scope,
        }
    }
}

/// One exact pure proposal, revalidated against the eventual locked current row.
/// The last death may carry the one-time terminal candidate, never a commit.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedJob9TutorialEvent {
    selection: NativePinnedLiveSelection,
    event: NativePinnedJob9TutorialEvent,
    before: ValidatedNativePinnedJob9TutorialPayload,
    before_bytes: Vec<u8>,
    after: ValidatedNativePinnedJob9TutorialPayload,
    after_bytes: Vec<u8>,
    progression: Option<LevelProgressionPlan>,
    completion: Option<NativeJob9TutorialCompletion>,
}

impl PendingNativePinnedJob9TutorialEvent {
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }

    pub fn event(&self) -> NativePinnedJob9TutorialEvent {
        self.event
    }

    pub fn before(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.before
    }

    pub fn before_bytes(&self) -> &[u8] {
        &self.before_bytes
    }

    pub fn after(&self) -> &ValidatedNativePinnedJob9TutorialPayload {
        &self.after
    }

    pub fn after_bytes(&self) -> &[u8] {
        &self.after_bytes
    }

    pub fn progression(&self) -> Option<LevelProgressionPlan> {
        self.progression
    }

    pub fn completion(&self) -> Option<NativeJob9TutorialCompletion> {
        self.completion
    }

    pub fn changes_state(&self) -> bool {
        self.before != self.after
    }
}

pub struct NativePinnedJob9TutorialCodec {
    generation: NonZeroU64,
    projection: NativePinnedLiveCodec,
}

impl NativePinnedJob9TutorialCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedJob9TutorialCodecError> {
        Ok(Self {
            generation,
            projection: NativePinnedLiveCodec::new(generation, profile_id)?,
        })
    }

    fn pack(
        &self,
        revision: u64,
        progression: OriginalLevelXp,
        ledger: Option<&NativeJob9TutorialXpLedger>,
        projection: &[u8],
    ) -> Result<Vec<u8>, NativePinnedJob9TutorialCodecError> {
        use NativePinnedJob9TutorialCodecError as E;
        if projection.len() > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&NATIVE_PINNED_JOB9_TUTORIAL_CODEC_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes.push(progression.level());
        bytes.extend_from_slice(&progression.total_exp().to_le_bytes());
        bytes.push(u8::from(ledger.is_some()));
        bytes.extend_from_slice(
            &u32::try_from(projection.len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        if let Some(ledger) = ledger {
            bytes.extend_from_slice(&ledger.encode_canonical());
        }
        bytes.extend_from_slice(projection);
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        Ok(bytes)
    }

    /// Old committed Memory roles can provide a genuine fresh birth anchor only.
    /// The prior restricted tutorial/fixed 1000 path is never read as full J9T1.
    pub fn encode_fresh(
        &self,
        role: &NativePinnedCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativePinnedJob9TutorialCodecError> {
        use NativePinnedJob9TutorialCodecError as E;
        if role.revision() != 0
            || role.tutorial_finished()
            || role.live_progression() != OriginalLevelXp::level_one()
            || role.live_skill179().is_some()
            || role.current_skills() != role.birth_profile().career().skills()
        {
            return Err(E::UnsupportedState);
        }
        let projection = self.projection.encode(role)?;
        let bytes = self.pack(0, role.live_progression(), None, &projection)?;
        self.decode(&bytes, role.identity(), 0)?;
        Ok(bytes)
    }

    pub fn prepare_uncommitted_birth(
        &self,
        candidate: &NativePinnedBirthCandidate,
    ) -> Result<PreparedNativePinnedJob9TutorialBirth, NativePinnedJob9TutorialCodecError> {
        let prepared = self.projection.prepare_uncommitted_birth(candidate)?;
        let birth_bytes = prepared.birth_bytes().to_vec();
        let live_bytes = self.pack(0, OriginalLevelXp::level_one(), None, prepared.live_bytes())?;
        let payload = self.decode(&live_bytes, candidate.allocation().member(), 0)?;
        Ok(PreparedNativePinnedJob9TutorialBirth {
            birth_bytes,
            live_bytes,
            payload,
        })
    }

    /// Strict NPT1 data validation. Expected immutable role identity and full
    /// role revision come from the external row. The run identifier in the
    /// validated bytes is descriptive; only an independent host may resume it.
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativePinnedJob9TutorialPayload, NativePinnedJob9TutorialCodecError> {
        use NativePinnedJob9TutorialCodecError as E;
        if bytes.len() > MAX_NATIVE_PINNED_JOB9_TUTORIAL_BYTES {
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
        let u64_at =
            |at: usize| u64::from_le_bytes(header[at..at + 8].try_into().expect("fixed header"));
        if u16::from_le_bytes([header[4], header[5]]) != NATIVE_PINNED_JOB9_TUTORIAL_CODEC_VERSION {
            return Err(E::UnsupportedVersion);
        }
        if u64_at(6) != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        let revision = u64_at(14);
        if revision != expected_revision {
            return Err(E::RevisionMismatch);
        }
        let progression =
            OriginalLevelXp::restore(header[22], u64_at(23)).map_err(|_| E::UnsupportedState)?;
        let ledger_len = match header[31] {
            0 => 0,
            1 => NATIVE_JOB9_TUTORIAL_LEDGER_BYTES,
            _ => return Err(E::UnsupportedState),
        };
        let projection_len = usize::try_from(u32::from_le_bytes(
            header[32..36].try_into().map_err(|_| E::Truncated)?,
        ))
        .map_err(|_| E::TooLarge)?;
        if projection_len > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        let inner_start = HEADER_BYTES + ledger_len;
        let ledger_bytes = body.get(HEADER_BYTES..inner_start).ok_or(E::Truncated)?;
        let projection_bytes = body.get(inner_start..).ok_or(E::Truncated)?;
        if projection_bytes.len() != projection_len {
            return Err(if projection_bytes.len() < projection_len {
                E::Truncated
            } else {
                E::TrailingData
            });
        }

        // Derive the embedded NPL1 projection version from the fixed shape
        // before decoding. The J9T1 fields are revalidated against current XP
        // and exact identity below; no raw field grants terminal status.
        let (run_delta, terminal_hint) = if ledger_len == 0 {
            (0, false)
        } else {
            let local_revision =
                u64::from_le_bytes(ledger_bytes[39..47].try_into().map_err(|_| E::Truncated)?);
            let terminal = ledger_bytes[36] == 6 && ledger_bytes[37..39] == [255, 255];
            (
                local_revision.checked_add(1).ok_or(E::RevisionMismatch)?,
                terminal,
            )
        };
        let asset_revision = revision.checked_sub(run_delta).ok_or(E::RevisionMismatch)?;
        // First supported full route has no verified wear-change/durability
        // or training transition. Do not accept an otherwise plausible asset revision.
        if asset_revision != 0 {
            return Err(E::UnsupportedState);
        }
        let inner_revision = asset_revision
            .checked_add(u64::from(u8::from(terminal_hint)))
            .ok_or(E::RevisionMismatch)?;
        let projection =
            self.projection
                .decode(projection_bytes, expected_identity, inner_revision)?;
        let birth = projection.birth();
        if birth.profile().career().job() != 9
            || birth.profile().career().branch() != 0
            || projection.live_starter().scope().revision != 0
            || projection.live_starter().instances() != birth.items().instances()
        {
            return Err(E::UnsupportedState);
        }

        let ledger = if ledger_len == 0 {
            if progression != OriginalLevelXp::level_one() || projection.tutorial_finished() {
                return Err(E::UnsupportedState);
            }
            None
        } else {
            let run = NonZeroU64::new(u64::from_le_bytes(
                ledger_bytes[28..36].try_into().map_err(|_| E::Truncated)?,
            ))
            .ok_or(E::UnsupportedState)?;
            let scope = NativeJob9TutorialScope {
                realm: expected_identity.realm,
                owner: expected_identity.owner,
                character: expected_identity.id,
                run,
            };
            let ledger = NativeJob9TutorialXpLedger::decode_canonical(
                ledger_bytes,
                scope,
                birth.profile(),
                progression,
            )?;
            if ledger.is_complete() != projection.tutorial_finished()
                || ledger.revision().checked_add(1) != Some(revision)
            {
                return Err(E::RevisionMismatch);
            }
            Some(ledger)
        };
        let birth_bytes = self
            .projection
            .birth_codec
            .encode_historical_birth(expected_identity, birth.profile(), birth.items())
            .map_err(NativePinnedLiveCodecError::Birth)?;
        if self.pack(revision, progression, ledger.as_ref(), projection_bytes)? != bytes {
            return Err(E::NonCanonicalPayload);
        }
        Ok(ValidatedNativePinnedJob9TutorialPayload {
            generation: self.generation,
            revision,
            projection,
            projection_bytes: projection_bytes.to_vec(),
            birth_bytes,
            progression,
            ledger,
        })
    }

    fn checked_current(
        &self,
        before: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        scope: NativeJob9TutorialScope,
    ) -> Result<Vec<u8>, NativePinnedJob9TutorialTransitionError> {
        use NativePinnedJob9TutorialTransitionError as E;
        let identity = before.identity();
        if identity.realm != selection.realm
            || identity.owner != selection.owner
            || identity.id != selection.character
            || scope.realm != selection.realm
            || scope.owner != selection.owner
            || scope.character != selection.character
            || before
                .ledger()
                .is_some_and(|ledger| ledger.scope() != scope)
        {
            return Err(E::WrongScope);
        }
        if before.revision() != selection.expected_role_revision {
            return Err(E::StaleRole);
        }
        if before.generation != self.generation {
            return Err(NativePinnedJob9TutorialCodecError::RulesMismatch.into());
        }
        let bytes = self.pack(
            before.revision(),
            before.live_progression(),
            before.ledger(),
            &before.projection_bytes,
        )?;
        if self.decode(&bytes, identity, before.revision())? != *before {
            return Err(E::CurrentChanged);
        }
        Ok(bytes)
    }

    /// Pure exact next state. Only the genuine first accepted final death
    /// proposal creates the tutorial marker; a decoded terminal marker or
    /// completion_candidate cannot execute that transition independently.
    pub fn plan_event(
        &self,
        before: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        event: NativePinnedJob9TutorialEvent,
    ) -> Result<PendingNativePinnedJob9TutorialEvent, NativePinnedJob9TutorialTransitionError> {
        use NativePinnedJob9TutorialTransitionError as E;
        let before_bytes = self.checked_current(before, selection, event.scope())?;
        let current_xp = before.live_progression();
        let (ledger, progression, completion) = match event {
            NativePinnedJob9TutorialEvent::Start(scope) => {
                if before.ledger().is_some() {
                    return Err(E::AlreadyStarted);
                }
                (
                    NativeJob9TutorialXpLedger::start(
                        scope,
                        before.birth().profile(),
                        current_xp,
                        before.tutorial_finished(),
                    )?,
                    None,
                    None,
                )
            }
            NativePinnedJob9TutorialEvent::Loaded(load) => (
                before.ledger().ok_or(E::NotStarted)?.plan_loaded(
                    load.scope,
                    load.expected_revision,
                    current_xp,
                    load.map,
                    load.x,
                    load.y,
                )?,
                None,
                None,
            ),
            NativePinnedJob9TutorialEvent::Death(death) => {
                let plan = before
                    .ledger()
                    .ok_or(E::NotStarted)?
                    .plan_observed_death(death, current_xp)?;
                (plan.next().clone(), plan.progression(), plan.completion())
            }
        };
        let changed = before.ledger() != Some(&ledger);
        let after_revision = if changed {
            before
                .revision()
                .checked_add(1)
                .ok_or(E::RevisionOverflow)?
        } else {
            before.revision()
        };
        let after_xp = progression.map_or(current_xp, |plan| plan.after);
        let terminal = before.tutorial_finished() || completion.is_some();
        // A replay must preserve current bytes and cannot produce a terminal or XP proposal.
        if (!changed && (progression.is_some() || completion.is_some()))
            || terminal != ledger.is_complete()
        {
            return Err(E::CurrentChanged);
        }
        let projection = self
            .projection
            .canonical(
                before.birth_bytes(),
                u64::from(u8::from(terminal)),
                terminal,
                before.live_starter(),
            )
            .map_err(NativePinnedJob9TutorialCodecError::Projection)?;
        let after_bytes = self.pack(after_revision, after_xp, Some(&ledger), &projection)?;
        let after = self.decode(&after_bytes, before.identity(), after_revision)?;
        if after.birth() != before.birth()
            || after.live_starter() != before.live_starter()
            || (!changed && (after != *before || after_bytes != before_bytes))
        {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedJob9TutorialEvent {
            selection,
            event,
            before: before.clone(),
            before_bytes,
            after,
            after_bytes,
            progression,
            completion,
        })
    }

    pub fn revalidate_event(
        &self,
        current: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        event: NativePinnedJob9TutorialEvent,
        pending: &PendingNativePinnedJob9TutorialEvent,
    ) -> Result<(), NativePinnedJob9TutorialTransitionError> {
        use NativePinnedJob9TutorialTransitionError as E;
        if selection != pending.selection || event != pending.event {
            return Err(E::RequestMismatch);
        }
        if current.revision() != pending.before.revision() {
            return Err(E::StaleRole);
        }
        if current != &pending.before || &self.plan_event(current, selection, event)? != pending {
            return Err(E::CurrentChanged);
        }
        Ok(())
    }

    /// Full tested route already exceeds the C475 level-2 floor. This is a
    /// projection only, never an early floor grant or actual return proof.
    pub fn plan_c475_after_complete(
        &self,
        current: &ValidatedNativePinnedJob9TutorialPayload,
        selection: NativePinnedLiveSelection,
        scope: NativeJob9TutorialScope,
        expected_local_revision: u64,
    ) -> Result<LevelProgressionPlan, NativePinnedJob9TutorialTransitionError> {
        use NativePinnedJob9TutorialTransitionError as E;
        self.checked_current(current, selection, scope)?;
        let plan = current
            .ledger()
            .ok_or(E::NotStarted)?
            .plan_c475_after_complete(scope, expected_local_revision, current.live_progression())?;
        if plan.before != plan.after || plan.applied_character_exp != 0 {
            return Err(E::CurrentChanged);
        }
        Ok(plan)
    }
}
