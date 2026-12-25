//! NPL2: closed pinned role representation including the exact fixed tutorial Lv2 floor.
//! Internal NPL1 projection validates only tutorial/positions, never actual full role or receipt.
use crate::{
    memory_native_birth::NativePinnedCommittedRoleRecord,
    native_birth_codec::{MAX_NATIVE_BIRTH_BYTES, crc32},
    native_pinned_birth_codec::{
        NativePinnedBirthCodec, NativePinnedBirthCodecError, ValidatedNativePinnedBirthPayload,
    },
    native_pinned_live_codec::{
        MAX_NATIVE_PINNED_LIVE_BYTES, NATIVE_PINNED_LIVE_CODEC_VERSION, NativePinnedLiveCodec,
        NativePinnedLiveCodecError, NativePinnedLiveSelection, NativePinnedLiveTransitionError,
        ValidatedNativePinnedLivePayload,
    },
};
use dof100_domain::{
    native_birth_item_ledger::BirthEquipmentPosition as Position,
    native_initial_career::InitialSkill,
    native_level_progression::{LevelProgressionPlan, OriginalLevelXp, experience_for_level},
    native_pinned_birth_candidate::NativePinnedBirthCandidate,
    native_pinned_roster::NativePinnedRosterMember,
    native_skill179::{NativeSkill179State, Skill179Scope},
    native_starter_equipment::FreshStarterAttributes,
    native_starter_move::{
        NativeStarterMoveState, StarterMoveError, StarterMoveReceipt, StarterMoveRequest,
    },
    native_tutorial::{NativeTutorialRun, PendingTutorialCompletion, TutorialError, TutorialScope},
};
use std::num::NonZeroU64;

const MAGIC: &[u8; 4] = b"NPL2";
pub const NATIVE_PINNED_PROGRESSION_CODEC_VERSION: u16 = 2;
pub const MAX_NATIVE_PINNED_PROGRESSION_BYTES: usize = MAX_NATIVE_PINNED_LIVE_BYTES + 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedProgressionCodecError {
    Birth(NativePinnedBirthCodecError),
    Projection(NativePinnedLiveCodecError),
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
impl From<NativePinnedBirthCodecError> for NativePinnedProgressionCodecError {
    fn from(value: NativePinnedBirthCodecError) -> Self {
        Self::Birth(value)
    }
}
impl From<NativePinnedLiveCodecError> for NativePinnedProgressionCodecError {
    fn from(value: NativePinnedLiveCodecError) -> Self {
        Self::Projection(value)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedProgressionTransitionError {
    Codec(NativePinnedProgressionCodecError),
    WrongScope,
    StaleRole,
    RequestMismatch,
    CurrentChanged,
    AlreadyFinished,
    RevisionOverflow,
    NotFixedLevel2,
    Move(StarterMoveError),
    Tutorial(TutorialError),
}
impl From<NativePinnedProgressionCodecError> for NativePinnedProgressionTransitionError {
    fn from(value: NativePinnedProgressionCodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<NativePinnedLiveTransitionError> for NativePinnedProgressionTransitionError {
    fn from(value: NativePinnedLiveTransitionError) -> Self {
        use NativePinnedLiveTransitionError as L;
        match value {
            L::Codec(e) => Self::Codec(e.into()),
            L::WrongScope => Self::WrongScope,
            L::StaleRole => Self::StaleRole,
            L::RequestMismatch => Self::RequestMismatch,
            L::CurrentChanged => Self::CurrentChanged,
            L::AlreadyFinished => Self::AlreadyFinished,
            L::RevisionOverflow => Self::RevisionOverflow,
            L::Move(e) => Self::Move(e),
            L::Tutorial(e) => Self::Tutorial(e),
        }
    }
}

/// Validated canonical bytes, not a committed role, authentication or actual restoration.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedProgressionPayload {
    generation: NonZeroU64,
    revision: u64,
    projection: ValidatedNativePinnedLivePayload,
    projection_bytes: Vec<u8>,
    birth_bytes: Vec<u8>,
    progression: OriginalLevelXp,
    skill: Option<NativeSkill179State>,
}
impl ValidatedNativePinnedProgressionPayload {
    pub fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.projection.birth()
    }
    pub fn birth_bytes(&self) -> &[u8] {
        &self.birth_bytes
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.projection.identity()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn tutorial_finished(&self) -> bool {
        self.projection.tutorial_finished()
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        self.projection.live_starter()
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.progression
    }
    pub fn live_skill179(&self) -> Option<&NativeSkill179State> {
        self.skill.as_ref()
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        self.skill.as_ref().map_or(
            self.birth().profile().career().skills(),
            NativeSkill179State::skills,
        )
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.skill.as_ref().map_or(0, NativeSkill179State::paid_sp)
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        &[]
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        &[]
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedProgressionBirth {
    birth_bytes: Vec<u8>,
    live_bytes: Vec<u8>,
    payload: ValidatedNativePinnedProgressionPayload,
}
impl PreparedNativePinnedProgressionBirth {
    pub fn birth_bytes(&self) -> &[u8] {
        &self.birth_bytes
    }
    pub fn live_bytes(&self) -> &[u8] {
        &self.live_bytes
    }
    pub fn payload(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.payload
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct PendingPair {
    before: ValidatedNativePinnedProgressionPayload,
    before_bytes: Vec<u8>,
    after: ValidatedNativePinnedProgressionPayload,
    after_bytes: Vec<u8>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedProgressionStarterMove {
    pair: PendingPair,
    selection: NativePinnedLiveSelection,
    request: StarterMoveRequest,
    movement: StarterMoveReceipt,
}
impl PendingNativePinnedProgressionStarterMove {
    pub fn before(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn movement(&self) -> StarterMoveReceipt {
        self.movement
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn request(&self) -> StarterMoveRequest {
        self.request
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedProgressionTutorial {
    pair: PendingPair,
    selection: NativePinnedLiveSelection,
    origin: TutorialScope,
    settled: TutorialScope,
    candidate: PendingTutorialCompletion,
}
impl PendingNativePinnedProgressionTutorial {
    pub fn before(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn settled_scope(&self) -> TutorialScope {
        self.settled
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedLevel2 {
    pair: PendingPair,
    selection: NativePinnedLiveSelection,
    tutorial: PendingNativePinnedProgressionTutorial,
    progression: LevelProgressionPlan,
}
impl PendingNativePinnedLevel2 {
    pub fn before(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedProgressionPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn progression(&self) -> LevelProgressionPlan {
        self.progression
    }
}

pub struct NativePinnedProgressionCodec {
    generation: NonZeroU64,
    birth_codec: NativePinnedBirthCodec,
    projection_codec: NativePinnedLiveCodec,
}

fn fixed_level2() -> Result<OriginalLevelXp, NativePinnedProgressionCodecError> {
    OriginalLevelXp::restore(2, 1000)
        .map_err(|_| NativePinnedProgressionCodecError::UnsupportedState)
}
fn expected_skill(
    projection: &ValidatedNativePinnedLivePayload,
    progression: OriginalLevelXp,
) -> Result<Option<NativeSkill179State>, NativePinnedProgressionCodecError> {
    use NativePinnedProgressionCodecError as E;
    if progression == OriginalLevelXp::level_one() {
        return Ok(None);
    }
    if progression != fixed_level2()? || !projection.tutorial_finished() {
        return Err(E::UnsupportedState);
    }
    let identity = projection.identity();
    let state = NativeSkill179State::from_fresh(
        Skill179Scope {
            owner: identity.owner,
            character: identity.id,
            revision: 0,
        },
        projection.birth().profile(),
        progression,
    )
    .map_err(|_| E::UnsupportedState)?;
    if state.paid_sp() != 0
        || state.scope().revision != 0
        || state.available_sp() != 30
        || state.skills() != projection.birth().profile().career().skills()
    {
        return Err(E::UnsupportedState);
    }
    Ok(Some(state))
}
fn projected_revision(
    full: u64,
    progression: OriginalLevelXp,
) -> Result<u64, NativePinnedProgressionCodecError> {
    use NativePinnedProgressionCodecError as E;
    if progression == OriginalLevelXp::level_one() {
        Ok(full)
    } else if progression == fixed_level2()? {
        full.checked_sub(1).ok_or(E::RevisionMismatch)
    } else {
        Err(E::UnsupportedState)
    }
}

impl NativePinnedProgressionCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedProgressionCodecError> {
        Ok(Self {
            generation,
            birth_codec: NativePinnedBirthCodec::new(generation, profile_id)?,
            projection_codec: NativePinnedLiveCodec::new(generation, profile_id)?,
        })
    }
    /// Actual Memory current state must exactly match the closed NPL2 model, not only a revision.
    pub fn encode(
        &self,
        role: &NativePinnedCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativePinnedProgressionCodecError> {
        use NativePinnedProgressionCodecError as E;
        if !role.native_quests().raw_accepted().is_empty()
            || !role.native_quests().raw_completed().is_empty()
        {
            return Err(E::UnsupportedState);
        }
        let identity = role.identity();
        let progression = role.live_progression();
        let projected = projected_revision(role.revision(), progression)?;
        let history = self.birth_codec.encode_historical_birth(
            identity,
            role.birth_profile(),
            role.items(),
        )?;
        // Build only an internal NPL1 position/tutor projection; the old codec validates it.
        // Do not invoke old actual-role encoding on a progressed role or forge a role object.
        let projection_bytes = self.write_projection(
            &history,
            projected,
            role.tutorial_finished(),
            role.live_starter(),
        )?;
        let bytes = self.envelope(role.revision(), progression, &projection_bytes)?;
        let validated = self.decode(&bytes, identity, role.revision())?;
        if validated.live_starter() != role.live_starter()
            || validated.live_skill179() != role.live_skill179()
            || validated.live_progression() != progression
            || validated.current_skill_paid_sp() != role.current_skill_paid_sp()
            || validated.current_skills() != role.current_skills()
            || validated.birth().profile() != role.birth_profile()
            || validated.birth().items() != role.items()
        {
            return Err(E::UnsupportedState);
        }
        Ok(bytes)
    }

    pub fn prepare_uncommitted_birth(
        &self,
        candidate: &NativePinnedBirthCandidate,
    ) -> Result<PreparedNativePinnedProgressionBirth, NativePinnedProgressionCodecError> {
        let prepared = self.projection_codec.prepare_uncommitted_birth(candidate)?;
        let bytes = self.envelope(0, OriginalLevelXp::level_one(), prepared.live_bytes())?;
        let payload = self.decode(&bytes, candidate.allocation().member(), 0)?;
        if payload.birth_bytes() != prepared.birth_bytes()
            || payload.projection != *prepared.payload()
        {
            return Err(NativePinnedProgressionCodecError::NonCanonicalPayload);
        }
        Ok(PreparedNativePinnedProgressionBirth {
            birth_bytes: prepared.birth_bytes().to_vec(),
            live_bytes: bytes,
            payload,
        })
    }

    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativePinnedProgressionPayload, NativePinnedProgressionCodecError> {
        use NativePinnedProgressionCodecError as E;
        if bytes.len() > MAX_NATIVE_PINNED_PROGRESSION_BYTES {
            return Err(E::TooLarge);
        }
        let end = bytes.len().checked_sub(4).ok_or(E::Truncated)?;
        let (body, check) = bytes.split_at(end);
        if crc32(body) != u32::from_le_bytes(check.try_into().map_err(|_| E::Truncated)?) {
            return Err(E::ChecksumMismatch);
        }
        let mut r = Reader(body);
        if r.take(4)? != MAGIC {
            return Err(E::InvalidMagic);
        }
        if r.u16()? != NATIVE_PINNED_PROGRESSION_CODEC_VERSION {
            return Err(E::UnsupportedVersion);
        }
        if r.u64()? != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        let revision = r.u64()?;
        if revision != expected_revision {
            return Err(E::RevisionMismatch);
        }
        let level = r.byte()?;
        let total_exp = r.u64()?;
        let present = r.byte()?;
        let skill_revision = r.u64()?;
        let paid_sp = r.u16()?;
        let natural_sp = r.u16()?;
        let progression = match (
            level,
            total_exp,
            present,
            skill_revision,
            paid_sp,
            natural_sp,
        ) {
            (1, 0, 0, 0, 0, 0) => OriginalLevelXp::level_one(),
            (2, 1000, 1, 0, 0, 30) => fixed_level2()?,
            _ => return Err(E::UnsupportedState),
        };
        let size = usize::try_from(r.u32()?).map_err(|_| E::TooLarge)?;
        if size > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        let projection_bytes = r.take(size)?;
        if !r.0.is_empty() {
            return Err(E::TrailingData);
        }
        let projected = projected_revision(revision, progression)?;
        let projection =
            self.projection_codec
                .decode(projection_bytes, expected_identity, projected)?;
        // The inner validator checks projected=asset+bool(tutorial); the extra full revision is
        // allowed only for this exact fixed-progress stage after tutorial, never skill training.
        let skill = expected_skill(&projection, progression)?;
        let birth_bytes = self.birth_codec.encode_historical_birth(
            projection.identity(),
            projection.birth().profile(),
            projection.birth().items(),
        )?;
        if self
            .envelope(revision, progression, projection_bytes)?
            .as_slice()
            != bytes
        {
            return Err(E::NonCanonicalPayload);
        }
        Ok(ValidatedNativePinnedProgressionPayload {
            generation: self.generation,
            revision,
            projection,
            projection_bytes: projection_bytes.to_vec(),
            birth_bytes,
            progression,
            skill,
        })
    }

    fn envelope(
        &self,
        revision: u64,
        progression: OriginalLevelXp,
        projection: &[u8],
    ) -> Result<Vec<u8>, NativePinnedProgressionCodecError> {
        use NativePinnedProgressionCodecError as E;
        if projection.len() > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        projected_revision(revision, progression)?;
        let lvl2 = progression == fixed_level2()?;
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&NATIVE_PINNED_PROGRESSION_CODEC_VERSION.to_le_bytes());
        out.extend_from_slice(&self.generation.get().to_le_bytes());
        out.extend_from_slice(&revision.to_le_bytes());
        out.push(progression.level());
        out.extend_from_slice(&progression.total_exp().to_le_bytes());
        out.push(u8::from(lvl2));
        out.extend_from_slice(&0u64.to_le_bytes()); // exact initial skill revision only, no learned/refunded state
        out.extend_from_slice(&0u16.to_le_bytes()); // paid SP
        out.extend_from_slice(&progression.natural_points().sp.to_le_bytes());
        out.extend_from_slice(
            &u32::try_from(projection.len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        out.extend_from_slice(projection);
        let check = crc32(&out);
        out.extend_from_slice(&check.to_le_bytes());
        if out.len() > MAX_NATIVE_PINNED_PROGRESSION_BYTES {
            return Err(E::TooLarge);
        }
        Ok(out)
    }

    // Exact NPL1 canonical projection layout; all validation remains in existing NPL1 decoder.
    // Only actual immutable history and actual live starter fields are serialized here.
    fn write_projection(
        &self,
        history: &[u8],
        revision: u64,
        tutorial_finished: bool,
        live: &NativeStarterMoveState,
    ) -> Result<Vec<u8>, NativePinnedProgressionCodecError> {
        use NativePinnedProgressionCodecError as E;
        if history.len() > MAX_NATIVE_BIRTH_BYTES {
            return Err(E::TooLarge);
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"NPL1");
        bytes.extend_from_slice(&NATIVE_PINNED_LIVE_CODEC_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(history.len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(history);
        let scope = live.scope();
        for value in [
            scope.owner.get(),
            scope.character.get(),
            scope.revision,
            live.next_instance().get(),
        ] {
            bytes.extend_from_slice(&value.to_le_bytes());
        }
        bytes.push(u8::from(tutorial_finished));
        bytes.push(6);
        for row in live.instances() {
            bytes.extend_from_slice(&row.local_id.get().to_le_bytes());
            bytes.extend_from_slice(&row.item.get().to_le_bytes());
            let (kind, position) = match row.position {
                Position::Worn(slot) => (1, u16::from(slot.internal_slot())),
                Position::Bag(slot) => (2, slot),
                _ => return Err(E::UnsupportedState),
            };
            bytes.push(kind);
            bytes.extend_from_slice(&position.to_le_bytes());
            bytes.push(row.quantity);
            bytes.extend_from_slice(&row.current_durability.to_le_bytes());
            bytes.push(match row.attributes {
                FreshStarterAttributes::NoExplicitRecords => 0,
            });
            bytes.push(u8::from(row.locked));
        }
        bytes.extend_from_slice(&[0; 6]);
        let check = crc32(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        if bytes.len() > MAX_NATIVE_PINNED_LIVE_BYTES {
            return Err(E::TooLarge);
        }
        Ok(bytes)
    }

    fn checked_before(
        &self,
        before: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
    ) -> Result<Vec<u8>, NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        let identity = before.identity();
        if identity.realm != selection.realm
            || identity.owner != selection.owner
            || identity.id != selection.character
        {
            return Err(E::WrongScope);
        }
        if before.revision() != selection.expected_role_revision {
            return Err(E::StaleRole);
        }
        if before.generation != self.generation {
            return Err(NativePinnedProgressionCodecError::RulesMismatch.into());
        }
        let bytes = self.envelope(
            before.revision(),
            before.live_progression(),
            &before.projection_bytes,
        )?;
        if self.decode(&bytes, identity, before.revision())? != *before {
            return Err(E::CurrentChanged);
        }
        Ok(bytes)
    }

    fn pair(
        &self,
        before: &ValidatedNativePinnedProgressionPayload,
        before_bytes: Vec<u8>,
        progression: OriginalLevelXp,
        projection: &[u8],
    ) -> Result<PendingPair, NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        let revision = before
            .revision()
            .checked_add(1)
            .ok_or(E::RevisionOverflow)?;
        let after_bytes = self.envelope(revision, progression, projection)?;
        let after = self.decode(&after_bytes, before.identity(), revision)?;
        if after.birth() != before.birth() || after.birth_bytes() != before.birth_bytes() {
            return Err(E::CurrentChanged);
        }
        Ok(PendingPair {
            before: before.clone(),
            before_bytes,
            after,
            after_bytes,
        })
    }

    pub fn plan_starter_move(
        &self,
        before: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        request: StarterMoveRequest,
    ) -> Result<PendingNativePinnedProgressionStarterMove, NativePinnedProgressionTransitionError>
    {
        use NativePinnedProgressionTransitionError as E;
        let before_bytes = self.checked_before(before, selection)?;
        let inner_selection = NativePinnedLiveSelection {
            expected_role_revision: before.projection.revision(),
            ..selection
        };
        let inner = self.projection_codec.plan_starter_move(
            &before.projection,
            inner_selection,
            request,
        )?;
        let pair = self.pair(
            before,
            before_bytes,
            before.live_progression(),
            inner.after_bytes(),
        )?;
        if pair.after.projection != *inner.after()
            || pair.after.live_skill179() != before.live_skill179()
            || pair.after.tutorial_finished() != before.tutorial_finished()
        {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedProgressionStarterMove {
            pair,
            selection,
            request,
            movement: inner.movement(),
        })
    }
    pub fn revalidate_starter_move(
        &self,
        current: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        request: StarterMoveRequest,
        pending: &PendingNativePinnedProgressionStarterMove,
    ) -> Result<(), NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        if selection != pending.selection || request != pending.request {
            return Err(E::RequestMismatch);
        }
        if current.revision() != pending.before().revision() {
            return Err(E::StaleRole);
        }
        if current != pending.before()
            || &self.plan_starter_move(current, selection, request)? != pending
        {
            return Err(E::CurrentChanged);
        }
        Ok(())
    }
    pub fn plan_tutorial_completion(
        &self,
        before: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
    ) -> Result<PendingNativePinnedProgressionTutorial, NativePinnedProgressionTransitionError>
    {
        use NativePinnedProgressionTransitionError as E;
        let before_bytes = self.checked_before(before, selection)?;
        if before.tutorial_finished() {
            return Err(E::AlreadyFinished);
        }
        if before.live_progression() != OriginalLevelXp::level_one() {
            return Err(E::NotFixedLevel2);
        }
        let inner = self.projection_codec.plan_tutorial_completion(
            &before.projection,
            selection,
            origin,
            run,
            candidate,
        )?;
        let pair = self.pair(
            before,
            before_bytes,
            before.live_progression(),
            inner.after_bytes(),
        )?;
        if pair.after.projection != *inner.after()
            || pair.after.live_starter() != before.live_starter()
            || pair.after.live_skill179().is_some()
        {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedProgressionTutorial {
            pair,
            selection,
            origin,
            settled: run.scope(),
            candidate,
        })
    }
    pub fn revalidate_tutorial_completion(
        &self,
        current: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
        pending: &PendingNativePinnedProgressionTutorial,
    ) -> Result<(), NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        if selection != pending.selection
            || origin != pending.origin
            || candidate != pending.candidate
            || run.scope() != pending.settled
        {
            return Err(E::RequestMismatch);
        }
        if current.revision() != pending.before().revision() {
            return Err(E::StaleRole);
        }
        if current != pending.before()
            || &self.plan_tutorial_completion(current, selection, origin, run, candidate)?
                != pending
        {
            return Err(E::CurrentChanged);
        }
        Ok(())
    }

    /// Same genuinely settled tutorial proposal and its exact after representation required.
    /// The caller must separately prove the actual repository-issued committed tutorial receipt
    /// and current locked world/role. This pure codec cannot attest a SQL or Memory commit.
    pub fn plan_fixed_level2(
        &self,
        current: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        tutorial: &PendingNativePinnedProgressionTutorial,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
    ) -> Result<PendingNativePinnedLevel2, NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        let before_bytes = self.checked_before(current, selection)?;
        self.revalidate_tutorial_completion(
            tutorial.before(),
            tutorial.selection,
            origin,
            run,
            candidate,
            tutorial,
        )?;
        if current.revision() != tutorial.after().revision() {
            return Err(E::StaleRole);
        }
        if current != tutorial.after() {
            return Err(E::CurrentChanged);
        }
        if !current.tutorial_finished()
            || current.live_progression() != OriginalLevelXp::level_one()
            || current.live_skill179().is_some()
        {
            return Err(E::NotFixedLevel2);
        }
        let amount = experience_for_level(2).map_err(|_| E::NotFixedLevel2)?;
        if amount != 1000 {
            return Err(E::NotFixedLevel2);
        }
        let progression = current.live_progression().plan_verified_amount(amount);
        if progression.after != fixed_level2()?
            || progression.natural_points_increase.sp != 30
            || progression.natural_points_increase.tp != 0
        {
            return Err(E::NotFixedLevel2);
        }
        let pair = self.pair(
            current,
            before_bytes,
            progression.after,
            &current.projection_bytes,
        )?;
        if pair.after.projection != current.projection || pair.after.live_skill179().is_none() {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedLevel2 {
            pair,
            selection,
            tutorial: tutorial.clone(),
            progression,
        })
    }
    // Keep the explicit original tutorial proof and SQL-facing revalidation contract visible.
    #[allow(clippy::too_many_arguments)]
    pub fn revalidate_fixed_level2(
        &self,
        current: &ValidatedNativePinnedProgressionPayload,
        selection: NativePinnedLiveSelection,
        tutorial: &PendingNativePinnedProgressionTutorial,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
        pending: &PendingNativePinnedLevel2,
    ) -> Result<(), NativePinnedProgressionTransitionError> {
        use NativePinnedProgressionTransitionError as E;
        if selection != pending.selection || tutorial != &pending.tutorial {
            return Err(E::RequestMismatch);
        }
        if current.revision() != pending.before().revision() {
            return Err(E::StaleRole);
        }
        if current != pending.before()
            || &self.plan_fixed_level2(current, selection, tutorial, origin, run, candidate)?
                != pending
        {
            return Err(E::CurrentChanged);
        }
        Ok(())
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], NativePinnedProgressionCodecError> {
        if n > self.0.len() {
            return Err(NativePinnedProgressionCodecError::Truncated);
        }
        let (front, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(front)
    }
    fn byte(&mut self) -> Result<u8, NativePinnedProgressionCodecError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, NativePinnedProgressionCodecError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().map_err(
            |_| NativePinnedProgressionCodecError::Truncated,
        )?))
    }
    fn u32(&mut self) -> Result<u32, NativePinnedProgressionCodecError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().map_err(
            |_| NativePinnedProgressionCodecError::Truncated,
        )?))
    }
    fn u64(&mut self) -> Result<u64, NativePinnedProgressionCodecError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().map_err(
            |_| NativePinnedProgressionCodecError::Truncated,
        )?))
    }
}

// Private parent helpers are shared only with this closed, versioned extension.
#[path = "native_pinned_skill_codec.rs"]
pub mod native_pinned_skill_codec;
