//! NPL3 closed live skill179 state, with private NPL2 projection of non-skill changes.
use super::{
    InitialSkill, LevelProgressionPlan, MAX_NATIVE_PINNED_PROGRESSION_BYTES,
    NativePinnedBirthCandidate, NativePinnedCommittedRoleRecord, NativePinnedLiveSelection,
    NativePinnedProgressionCodec, NativePinnedProgressionCodecError,
    NativePinnedProgressionTransitionError, NativePinnedRosterMember, NativeSkill179State,
    NativeStarterMoveState, NativeTutorialRun, NonZeroU64, OriginalLevelXp,
    PendingNativePinnedProgressionTutorial, PendingTutorialCompletion, Skill179Scope,
    StarterMoveError, StarterMoveReceipt, StarterMoveRequest, TutorialError, TutorialScope,
    ValidatedNativePinnedBirthPayload, ValidatedNativePinnedProgressionPayload, crc32,
};
use dof100_domain::native_skill179::{
    Skill179Direction, Skill179Error, Skill179Plan, Skill179Request, Skill179Scene,
};

const MAGIC: &[u8; 4] = b"NPL3";
pub const NATIVE_PINNED_SKILL_CODEC_VERSION: u16 = 3;
pub const MAX_NATIVE_PINNED_SKILL_BYTES: usize = MAX_NATIVE_PINNED_PROGRESSION_BYTES + 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedSkillCodecError {
    Projection(NativePinnedProgressionCodecError),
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
impl From<NativePinnedProgressionCodecError> for NativePinnedSkillCodecError {
    fn from(value: NativePinnedProgressionCodecError) -> Self {
        Self::Projection(value)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NativePinnedSkillTransitionError {
    Codec(NativePinnedSkillCodecError),
    WrongScope,
    StaleRole,
    RequestMismatch,
    CurrentChanged,
    AlreadyFinished,
    RevisionOverflow,
    NotFixedLevel2,
    Skill(Skill179Error),
    Move(StarterMoveError),
    Tutorial(TutorialError),
}
impl From<NativePinnedSkillCodecError> for NativePinnedSkillTransitionError {
    fn from(value: NativePinnedSkillCodecError) -> Self {
        Self::Codec(value)
    }
}
impl From<NativePinnedProgressionTransitionError> for NativePinnedSkillTransitionError {
    fn from(value: NativePinnedProgressionTransitionError) -> Self {
        use NativePinnedProgressionTransitionError as P;
        match value {
            P::Codec(e) => Self::Codec(e.into()),
            P::WrongScope => Self::WrongScope,
            P::StaleRole => Self::StaleRole,
            P::RequestMismatch => Self::RequestMismatch,
            P::CurrentChanged => Self::CurrentChanged,
            P::AlreadyFinished => Self::AlreadyFinished,
            P::RevisionOverflow => Self::RevisionOverflow,
            P::NotFixedLevel2 => Self::NotFixedLevel2,
            P::Move(e) => Self::Move(e),
            P::Tutorial(e) => Self::Tutorial(e),
        }
    }
}
/// Canonical validated state only, never a committed role or original scene receipt.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ValidatedNativePinnedSkillPayload {
    revision: u64,
    inner: ValidatedNativePinnedProgressionPayload,
    inner_bytes: Vec<u8>,
    skill: Option<NativeSkill179State>,
}
impl ValidatedNativePinnedSkillPayload {
    pub fn birth(&self) -> &ValidatedNativePinnedBirthPayload {
        self.inner.birth()
    }
    pub fn birth_bytes(&self) -> &[u8] {
        self.inner.birth_bytes()
    }
    pub fn identity(&self) -> &NativePinnedRosterMember {
        self.inner.identity()
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
    pub fn tutorial_finished(&self) -> bool {
        self.inner.tutorial_finished()
    }
    pub fn live_starter(&self) -> &NativeStarterMoveState {
        self.inner.live_starter()
    }
    pub fn live_progression(&self) -> OriginalLevelXp {
        self.inner.live_progression()
    }
    pub fn live_skill179(&self) -> Option<&NativeSkill179State> {
        self.skill.as_ref()
    }
    pub fn current_skills(&self) -> &[InitialSkill] {
        self.skill
            .as_ref()
            .map_or(self.inner.current_skills(), NativeSkill179State::skills)
    }
    pub fn current_skill_paid_sp(&self) -> u16 {
        self.skill.as_ref().map_or(0, NativeSkill179State::paid_sp)
    }
    pub fn raw_accepted_quests(&self) -> &[u32] {
        self.inner.raw_accepted_quests()
    }
    pub fn raw_completed_quests(&self) -> &[u32] {
        self.inner.raw_completed_quests()
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreparedNativePinnedSkillBirth {
    birth_bytes: Vec<u8>,
    live_bytes: Vec<u8>,
    payload: ValidatedNativePinnedSkillPayload,
}
impl PreparedNativePinnedSkillBirth {
    pub fn birth_bytes(&self) -> &[u8] {
        &self.birth_bytes
    }
    pub fn live_bytes(&self) -> &[u8] {
        &self.live_bytes
    }
    pub fn payload(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.payload
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
struct Pair {
    before: ValidatedNativePinnedSkillPayload,
    before_bytes: Vec<u8>,
    after: ValidatedNativePinnedSkillPayload,
    after_bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedSkillStarterMove {
    pair: Pair,
    selection: NativePinnedLiveSelection,
    request: StarterMoveRequest,
    movement: StarterMoveReceipt,
}
impl PendingNativePinnedSkillStarterMove {
    pub fn before(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn request(&self) -> StarterMoveRequest {
        self.request
    }
    pub fn movement(&self) -> StarterMoveReceipt {
        self.movement
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedSkillTutorial {
    pair: Pair,
    selection: NativePinnedLiveSelection,
    inner: PendingNativePinnedProgressionTutorial,
}
impl PendingNativePinnedSkillTutorial {
    pub fn before(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn settled_scope(&self) -> TutorialScope {
        self.inner.settled_scope()
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedSkillLevel2 {
    pair: Pair,
    selection: NativePinnedLiveSelection,
    tutorial: PendingNativePinnedSkillTutorial,
    progression: LevelProgressionPlan,
}
impl PendingNativePinnedSkillLevel2 {
    pub fn before(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedSkillPayload {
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

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingNativePinnedSkill179 {
    pair: Pair,
    selection: NativePinnedLiveSelection,
    request: Skill179Request,
    change: Skill179Plan,
}
impl PendingNativePinnedSkill179 {
    pub fn before(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.before
    }
    pub fn before_bytes(&self) -> &[u8] {
        &self.pair.before_bytes
    }
    pub fn after(&self) -> &ValidatedNativePinnedSkillPayload {
        &self.pair.after
    }
    pub fn after_bytes(&self) -> &[u8] {
        &self.pair.after_bytes
    }
    pub fn selection(&self) -> NativePinnedLiveSelection {
        self.selection
    }
    pub fn request(&self) -> Skill179Request {
        self.request
    }
    pub fn change(&self) -> Skill179Plan {
        self.change
    }
}

pub struct NativePinnedSkillCodec {
    generation: NonZeroU64,
    inner: NativePinnedProgressionCodec,
}
fn rank(state: &NativeSkill179State) -> u8 {
    state
        .skills()
        .iter()
        .find(|row| row.id == 179)
        .map_or(0, |row| row.rank)
}
fn coordinates(state: Option<&NativeSkill179State>) -> (u64, u8, u16) {
    state.map_or((0, 0, 0), |s| (s.scope().revision, rank(s), s.paid_sp()))
}
/// The four allowed ranks form a complete directed graph without self-loops.
/// Any even prefix can consist of two-edge cycles at the floor. We establish
/// reachability with at most three real pure transitions, not actual history.
fn witness(
    inner: &ValidatedNativePinnedProgressionPayload,
    rev: u64,
    target: u8,
    paid: u16,
) -> Result<Option<NativeSkill179State>, NativePinnedSkillCodecError> {
    use NativePinnedSkillCodecError as E;
    let Some(initial) = inner.live_skill179() else {
        return if (rev, target, paid) == (0, 0, 0) {
            Ok(None)
        } else {
            Err(E::UnsupportedState)
        };
    };
    let floor = initial.floor();
    let delta = target
        .checked_sub(floor)
        .filter(|&v| v <= 3)
        .ok_or(E::UnsupportedState)?;
    if paid != u16::from(delta) * 10 || (rev == 0 && delta != 0) || (rev == 1 && delta == 0) {
        return Err(E::UnsupportedState);
    }
    let count = match rev {
        0 => 0,
        1 => 1,
        n if n % 2 == 0 => 2,
        _ => 3,
    };
    let mut state = NativeSkill179State::from_fresh(
        Skill179Scope {
            revision: rev - count,
            ..initial.scope()
        },
        inner.birth().profile(),
        inner.live_progression(),
    )
    .map_err(|_| E::UnsupportedState)?;
    // Choose a simple suffix of exactly count non-self transitions. With
    // four vertices, there is always a distinct intermediate when needed.
    for step in 0..count {
        let old = rank(&state);
        let target_step = if step + 1 == count {
            target
        } else {
            (floor..=floor + 3)
                .find(|&r| r != old && r != target)
                .ok_or(E::UnsupportedState)?
        };
        let row = state.skills().iter().find(|row| row.id == 179);
        let request = Skill179Request {
            scope: state.scope(),
            skill: 179,
            scene: Skill179Scene::Town,
            direction: if target_step > old {
                Skill179Direction::Learn
            } else {
                Skill179Direction::Refund
            },
            count: target_step.abs_diff(old),
            expected_rank: old,
            expected_slot: row.map(|r| r.slot),
        };
        state.apply(request).map_err(|_| E::UnsupportedState)?;
    }
    if coordinates(Some(&state)) != (rev, target, paid) {
        return Err(E::UnsupportedState);
    }
    Ok(Some(state))
}

impl NativePinnedSkillCodec {
    pub fn new(
        generation: NonZeroU64,
        profile_id: &str,
    ) -> Result<Self, NativePinnedSkillCodecError> {
        Ok(Self {
            generation,
            inner: NativePinnedProgressionCodec::new(generation, profile_id)?,
        })
    }
    fn envelope(
        &self,
        revision: u64,
        state: Option<&NativeSkill179State>,
        inner: &[u8],
    ) -> Result<Vec<u8>, NativePinnedSkillCodecError> {
        use NativePinnedSkillCodecError as E;
        if inner.len() > MAX_NATIVE_PINNED_PROGRESSION_BYTES {
            return Err(E::TooLarge);
        }
        let (skill_rev, rank, paid) = coordinates(state);
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&NATIVE_PINNED_SKILL_CODEC_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.generation.get().to_le_bytes());
        bytes.extend_from_slice(&revision.to_le_bytes());
        bytes.extend_from_slice(&skill_rev.to_le_bytes());
        bytes.push(rank);
        bytes.extend_from_slice(&paid.to_le_bytes());
        bytes.extend_from_slice(
            &u32::try_from(inner.len())
                .map_err(|_| E::TooLarge)?
                .to_le_bytes(),
        );
        bytes.extend_from_slice(inner);
        let check = crc32(&bytes);
        bytes.extend_from_slice(&check.to_le_bytes());
        Ok(bytes)
    }
    pub fn decode(
        &self,
        bytes: &[u8],
        expected_identity: &NativePinnedRosterMember,
        expected_revision: u64,
    ) -> Result<ValidatedNativePinnedSkillPayload, NativePinnedSkillCodecError> {
        use NativePinnedSkillCodecError as E;
        if bytes.len() > MAX_NATIVE_PINNED_SKILL_BYTES {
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
        if r.u16()? != NATIVE_PINNED_SKILL_CODEC_VERSION {
            return Err(E::UnsupportedVersion);
        }
        if r.u64()? != self.generation.get() {
            return Err(E::RulesMismatch);
        }
        let revision = r.u64()?;
        if revision != expected_revision {
            return Err(E::RevisionMismatch);
        }
        let skill_rev = r.u64()?;
        let rank = r.byte()?;
        let paid = r.u16()?;
        let length = usize::try_from(r.u32()?).map_err(|_| E::TooLarge)?;
        if length > MAX_NATIVE_PINNED_PROGRESSION_BYTES {
            return Err(E::TooLarge);
        }
        let inner_bytes = r.take(length)?;
        if !r.0.is_empty() {
            return Err(E::TrailingData);
        }
        let projected = revision.checked_sub(skill_rev).ok_or(E::RevisionMismatch)?;
        let inner = self
            .inner
            .decode(inner_bytes, expected_identity, projected)?;
        let skill = witness(&inner, skill_rev, rank, paid)?;
        if self.envelope(revision, skill.as_ref(), inner_bytes)? != bytes {
            return Err(E::NonCanonicalPayload);
        }
        Ok(ValidatedNativePinnedSkillPayload {
            revision,
            inner,
            inner_bytes: inner_bytes.to_vec(),
            skill,
        })
    }
    pub fn encode(
        &self,
        role: &NativePinnedCommittedRoleRecord,
    ) -> Result<Vec<u8>, NativePinnedSkillCodecError> {
        use NativePinnedSkillCodecError as E;
        if !role.native_quests().raw_accepted().is_empty()
            || !role.native_quests().raw_completed().is_empty()
        {
            return Err(E::UnsupportedState);
        }
        let identity = role.identity();
        let progression = role.live_progression();
        let skill = role.live_skill179();
        let skill_rev = coordinates(skill).0;
        let inner_rev = role
            .revision()
            .checked_sub(skill_rev)
            .ok_or(E::RevisionMismatch)?;
        // Private NPL2 projection represents only non-skill changes, not an
        // actual NPL2 current role. Its strict old decoder remains unchanged.
        let projected = super::projected_revision(inner_rev, progression)?;
        let history = self
            .inner
            .birth_codec
            .encode_historical_birth(identity, role.birth_profile(), role.items())
            .map_err(NativePinnedProgressionCodecError::from)?;
        let positions = self.inner.write_projection(
            &history,
            projected,
            role.tutorial_finished(),
            role.live_starter(),
        )?;
        let inner = self.inner.envelope(inner_rev, progression, &positions)?;
        let bytes = self.envelope(role.revision(), skill, &inner)?;
        let validated = self.decode(&bytes, identity, role.revision())?;
        if validated.live_starter() != role.live_starter()
            || validated.live_skill179() != skill
            || validated.live_progression() != progression
            || validated.current_skills() != role.current_skills()
            || validated.current_skill_paid_sp() != role.current_skill_paid_sp()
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
    ) -> Result<PreparedNativePinnedSkillBirth, NativePinnedSkillCodecError> {
        let prepared = self.inner.prepare_uncommitted_birth(candidate)?;
        let bytes = self.envelope(0, None, prepared.live_bytes())?;
        let payload = self.decode(&bytes, candidate.allocation().member(), 0)?;
        if payload.birth_bytes() != prepared.birth_bytes() || payload.inner != *prepared.payload() {
            return Err(NativePinnedSkillCodecError::NonCanonicalPayload);
        }
        Ok(PreparedNativePinnedSkillBirth {
            birth_bytes: prepared.birth_bytes().to_vec(),
            live_bytes: bytes,
            payload,
        })
    }
    fn checked_before(
        &self,
        before: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
    ) -> Result<Vec<u8>, NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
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
        let bytes = self.envelope(
            before.revision(),
            before.live_skill179(),
            &before.inner_bytes,
        )?;
        if self.decode(&bytes, identity, before.revision())? != *before {
            return Err(E::CurrentChanged);
        }
        Ok(bytes)
    }
    fn pair(
        &self,
        before: &ValidatedNativePinnedSkillPayload,
        before_bytes: Vec<u8>,
        inner: &[u8],
        skill: Option<&NativeSkill179State>,
    ) -> Result<Pair, NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
        let revision = before
            .revision()
            .checked_add(1)
            .ok_or(E::RevisionOverflow)?;
        let after_bytes = self.envelope(revision, skill, inner)?;
        let after = self.decode(&after_bytes, before.identity(), revision)?;
        if after.birth_bytes() != before.birth_bytes() || after.live_skill179() != skill {
            return Err(E::CurrentChanged);
        }
        Ok(Pair {
            before: before.clone(),
            before_bytes,
            after,
            after_bytes,
        })
    }
    fn inner_selection(
        before: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
    ) -> NativePinnedLiveSelection {
        NativePinnedLiveSelection {
            expected_role_revision: before.inner.revision(),
            ..selection
        }
    }
    pub fn plan_starter_move(
        &self,
        before: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        request: StarterMoveRequest,
    ) -> Result<PendingNativePinnedSkillStarterMove, NativePinnedSkillTransitionError> {
        let bytes = self.checked_before(before, selection)?;
        let inner = self.inner.plan_starter_move(
            &before.inner,
            Self::inner_selection(before, selection),
            request,
        )?;
        let pair = self.pair(before, bytes, inner.after_bytes(), before.live_skill179())?;
        if pair.after.inner != *inner.after() {
            return Err(NativePinnedSkillTransitionError::CurrentChanged);
        }
        Ok(PendingNativePinnedSkillStarterMove {
            pair,
            selection,
            request,
            movement: inner.movement(),
        })
    }
    pub fn plan_tutorial_completion(
        &self,
        before: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
    ) -> Result<PendingNativePinnedSkillTutorial, NativePinnedSkillTransitionError> {
        let bytes = self.checked_before(before, selection)?;
        let inner = self.inner.plan_tutorial_completion(
            &before.inner,
            Self::inner_selection(before, selection),
            origin,
            run,
            candidate,
        )?;
        let pair = self.pair(before, bytes, inner.after_bytes(), None)?;
        if pair.after.inner != *inner.after() {
            return Err(NativePinnedSkillTransitionError::CurrentChanged);
        }
        Ok(PendingNativePinnedSkillTutorial {
            pair,
            selection,
            inner,
        })
    }
    pub fn plan_fixed_level2(
        &self,
        current: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        tutorial: &PendingNativePinnedSkillTutorial,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
    ) -> Result<PendingNativePinnedSkillLevel2, NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
        let bytes = self.checked_before(current, selection)?;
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
        let inner = self.inner.plan_fixed_level2(
            &current.inner,
            Self::inner_selection(current, selection),
            &tutorial.inner,
            origin,
            run,
            candidate,
        )?;
        let pair = self.pair(
            current,
            bytes,
            inner.after_bytes(),
            inner.after().live_skill179(),
        )?;
        if pair.after.inner != *inner.after() {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedSkillLevel2 {
            pair,
            selection,
            tutorial: tutorial.clone(),
            progression: inner.progression(),
        })
    }
    /// Pure legal skill change; trusted independent Town/session/owner and
    /// actual committed receipt must still be checked at the store boundary.
    pub fn plan_skill179(
        &self,
        before: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        request: Skill179Request,
    ) -> Result<PendingNativePinnedSkill179, NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
        let bytes = self.checked_before(before, selection)?;
        let mut skill = before.live_skill179().cloned().ok_or(E::NotFixedLevel2)?;
        let change = skill.apply(request).map_err(E::Skill)?;
        let pair = self.pair(before, bytes, &before.inner_bytes, Some(&skill))?;
        if pair.after.inner != before.inner {
            return Err(E::CurrentChanged);
        }
        Ok(PendingNativePinnedSkill179 {
            pair,
            selection,
            request,
            change,
        })
    }

    pub fn revalidate_starter_move(
        &self,
        current: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        request: StarterMoveRequest,
        pending: &PendingNativePinnedSkillStarterMove,
    ) -> Result<(), NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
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

    pub fn revalidate_tutorial_completion(
        &self,
        current: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
        pending: &PendingNativePinnedSkillTutorial,
    ) -> Result<(), NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
        if selection != pending.selection || run.scope() != pending.inner.settled_scope() {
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

    // Explicit settled tutorial proof and current role remain separate.
    #[allow(clippy::too_many_arguments)]
    pub fn revalidate_fixed_level2(
        &self,
        current: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        tutorial: &PendingNativePinnedSkillTutorial,
        origin: TutorialScope,
        run: &NativeTutorialRun,
        candidate: PendingTutorialCompletion,
        pending: &PendingNativePinnedSkillLevel2,
    ) -> Result<(), NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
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

    pub fn revalidate_skill179(
        &self,
        current: &ValidatedNativePinnedSkillPayload,
        selection: NativePinnedLiveSelection,
        request: Skill179Request,
        pending: &PendingNativePinnedSkill179,
    ) -> Result<(), NativePinnedSkillTransitionError> {
        use NativePinnedSkillTransitionError as E;
        if selection != pending.selection || request != pending.request {
            return Err(E::RequestMismatch);
        }
        if current.revision() != pending.before().revision() {
            return Err(E::StaleRole);
        }
        if current != pending.before()
            || &self.plan_skill179(current, selection, request)? != pending
        {
            return Err(E::CurrentChanged);
        }
        Ok(())
    }
}
struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], NativePinnedSkillCodecError> {
        if n > self.0.len() {
            return Err(NativePinnedSkillCodecError::Truncated);
        }
        let (front, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(front)
    }
    fn byte(&mut self) -> Result<u8, NativePinnedSkillCodecError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, NativePinnedSkillCodecError> {
        Ok(u16::from_le_bytes(
            self.take(2)?
                .try_into()
                .map_err(|_| NativePinnedSkillCodecError::Truncated)?,
        ))
    }
    fn u32(&mut self) -> Result<u32, NativePinnedSkillCodecError> {
        Ok(u32::from_le_bytes(
            self.take(4)?
                .try_into()
                .map_err(|_| NativePinnedSkillCodecError::Truncated)?,
        ))
    }
    fn u64(&mut self) -> Result<u64, NativePinnedSkillCodecError> {
        Ok(u64::from_le_bytes(
            self.take(8)?
                .try_into()
                .map_err(|_| NativePinnedSkillCodecError::Truncated)?,
        ))
    }
}
