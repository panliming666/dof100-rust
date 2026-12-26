//! Isolated schema18 actual Seria exchange using the same account pool
//! earned by the existing starter C26 transaction. No live host/auth or
//! arbitrary credit. Only source-proven ordinary one-unit exchange shape.
use super::{
    CurrentJob9Payload, E, MysqlPinnedJob9CreationSelection, MysqlPinnedJob9DisassemblyRepository,
    MysqlPinnedStarterMaterialCurrent, NativePinnedLiveSelection, PinnedSkillNamespace,
    SyntheticMysqlPinnedDisassemblyConfig, SyntheticMysqlPinnedSkillConfig,
    SyntheticSqlStarterSelection,
};
use dof100_domain::{
    AccountId, NativeRealmKey,
    content_stage::ContentStage,
    native_shared_materials::{
        SharedMaterialActorScope, SharedMaterialKind, SharedMaterialScope,
        VerifiedSeriaCubeExchange, plan_seria_cube_exchange,
    },
};
use dof100_server::HostContentStageConfig;
use mysql::prelude::Queryable;
use std::{num::NonZeroU64, path::Path};

pub struct SyntheticMysqlPinnedSeriaMaterialConfig {
    inner: SyntheticMysqlPinnedDisassemblyConfig,
}

impl SyntheticMysqlPinnedSeriaMaterialConfig {
    pub fn new(
        socket_dir: &Path,
        password: String,
        generation: NonZeroU64,
        marker: [u8; 16],
        realm: NativeRealmKey,
        profile_id: &str,
        requested: HostContentStageConfig,
    ) -> Result<Self, E> {
        if requested.requested() != ContentStage::Level100 {
            return Err(E::StageUnsupportedScope);
        }
        let mut inner = SyntheticMysqlPinnedSkillConfig::new_in_namespace(
            PinnedSkillNamespace::SeriaMaterial18,
            socket_dir,
            password,
            generation,
            marker,
            realm,
            profile_id,
        )?;
        inner.requested_stage = Some(ContentStage::Level100);
        Ok(Self {
            inner: SyntheticMysqlPinnedDisassemblyConfig { inner },
        })
    }
}

pub struct MysqlPinnedJob9SeriaMaterialRepository {
    inner: MysqlPinnedJob9DisassemblyRepository,
}

/// Synthetic host facts, not client fields or an authenticated online lease.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedSyntheticSeriaMaterialExchange {
    pub selection: NativePinnedLiveSelection,
    pub selection_generation: NonZeroU64,
    pub material_scope: SharedMaterialScope,
    pub town: u16,
    pub area: u16,
    pub ready: bool,
    pub no_active_run: bool,
    pub area_report_confirmed: bool,
    pub normal_channel: bool,
    pub no_special_party: bool,
    pub source_unlocked: bool,
    pub target_unlocked: bool,
}

impl MysqlPinnedJob9SeriaMaterialRepository {
    pub fn open(config: SyntheticMysqlPinnedSeriaMaterialConfig) -> Result<Self, E> {
        Ok(Self {
            inner: MysqlPinnedJob9DisassemblyRepository::open(config.inner)?,
        })
    }

    /// Same actual existing creation/tutorial/move/disassembly authority,
    /// not a second role or account store.
    pub fn starter_fixture(&self) -> &MysqlPinnedJob9DisassemblyRepository {
        &self.inner
    }

    pub fn observe_seria_selection<'a>(
        &'a self,
        owner: AccountId,
        issued: &MysqlPinnedJob9CreationSelection<'a>,
        index: u16,
        selected: NativePinnedLiveSelection,
        generation: NonZeroU64,
    ) -> Result<SyntheticSqlStarterSelection<'a>, E> {
        let repo = &self.inner;
        repo.inner.base.transaction(|tx| {
            let (stamp, state, _) = repo.inner.check_creation(tx, owner, issued)?;
            let roster = state.live_roster(repo.inner.realm(), owner)?;
            let member = roster.rows.get(usize::from(index)).ok_or(E::RoleNotFound)?;
            if selected
                != (NativePinnedLiveSelection {
                    realm: member.identity.realm,
                    owner,
                    character: member.identity.id,
                    expected_role_revision: member.role_revision,
                })
            {
                return Err(E::WrongRepository);
            }
            let current = repo.read_current(tx, owner, selected.character, stamp, &state)?;
            // The closed role encodings include complete initial equipment
            // and no ordinary bag metadata/quest or active run. Other role
            // generations are not admitted by this fixture.
            match &current.row.role {
                CurrentJob9Payload::Tutorial(role)
                    if role.revision() == 24 && role.tutorial_finished() => {}
                CurrentJob9Payload::Consumed(_) => {}
                _ => return Err(E::StageUnsupportedScope),
            }
            Ok(SyntheticSqlStarterSelection {
                repository: repo,
                current,
                generation,
            })
        })
    }

    /// C21 original shop15, NPC2, ordinary Town38/1, exact source-proven
    /// four color SKUs and one-unit actual tested quantity. The original
    /// domain planner knows the broader u16 range; this fixture does not
    /// infer unobserved bulk item metadata/limits. Unknown scope rejected.
    /// No packet preparation/publication; return only actual commit readback.
    pub fn exchange_c21(
        &self,
        selected: &SyntheticSqlStarterSelection<'_>,
        trusted: TrustedSyntheticSeriaMaterialExchange,
        body: &[u8],
    ) -> Result<MysqlPinnedStarterMaterialCurrent, E> {
        let target = parse_original_exchange(body)?;
        if trusted.town != 38
            || trusted.area != 1
            || !trusted.ready
            || !trusted.no_active_run
            || !trusted.area_report_confirmed
            || !trusted.normal_channel
            || !trusted.no_special_party
        {
            return Err(E::StageUnsupportedScope);
        }
        let repo = &self.inner;
        repo.inner.base.transaction(|tx| {
            let (stamp, before, current) = repo.check_current(
                tx, selected, trusted.selection, trusted.selection_generation,
            )?;
            match &current.row.role {
                CurrentJob9Payload::Tutorial(role) if role.revision() == 24 && role.tutorial_finished() => {}
                CurrentJob9Payload::Consumed(_) => {}
                _ => return Err(E::StageUnsupportedScope),
            }
            let actor = SharedMaterialActorScope {
                account: trusted.material_scope,
                role: trusted.selection.character,
                role_revision: trusted.selection.expected_role_revision,
                selection_generation: trusted.selection_generation,
            };
            let plan = plan_seria_cube_exchange(
                &current.materials, actor,
                VerifiedSeriaCubeExchange {
                    scope: actor,
                    target,
                    quantity: 1,
                    original_shop_validated: true,
                    current_owner_role_verified: true,
                    source_unlocked: trusted.source_unlocked,
                    target_unlocked: trusted.target_unlocked,
                },
            ).map_err(|_| E::InvalidRecord)?;
            // Static whitelist. No SQL identifier comes from raw packet
            // text. Only the actual target and the clear-cube cost change.
            let sql = match target {
                SharedMaterialKind::Cube3033 => "UPDATE pinned_skill_accounts SET material_revision=?,material_3037=?,material_3033=? WHERE realm_id=? AND owner_id=? AND material_revision=? AND material_3037=? AND material_3033=?",
                SharedMaterialKind::Cube3034 => "UPDATE pinned_skill_accounts SET material_revision=?,material_3037=?,material_3034=? WHERE realm_id=? AND owner_id=? AND material_revision=? AND material_3037=? AND material_3034=?",
                SharedMaterialKind::Cube3035 => "UPDATE pinned_skill_accounts SET material_revision=?,material_3037=?,material_3035=? WHERE realm_id=? AND owner_id=? AND material_revision=? AND material_3037=? AND material_3035=?",
                SharedMaterialKind::Cube3036 => "UPDATE pinned_skill_accounts SET material_revision=?,material_3037=?,material_3036=? WHERE realm_id=? AND owner_id=? AND material_revision=? AND material_3037=? AND material_3036=?",
                _ => return Err(E::InvalidRecord),
            };
            let owner = trusted.selection.owner;
            let realm = repo.inner.realm();
            let a = plan.after();
            let b = plan.before();
            tx.exec_drop(sql, (
                a.scope().revision, a.quantity(SharedMaterialKind::ColorlessCube), a.quantity(target),
                realm.get(), owner.get(), b.scope().revision,
                b.quantity(SharedMaterialKind::ColorlessCube), b.quantity(target),
            )).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(E::StaleRole);
            }
            // C# physical material authority and world revision advance once;
            // no physical ordinary role data changes for a plain exchange.
            // The checked native role remains byte-identical, not a second
            // account material ledger or a fabricated role lifecycle step.
            let world = before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
            tx.exec_drop(
                "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
                (world, realm.get(), before.revision, before.next_id, stamp.stage.max_level(), stamp.revision),
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 {
                return Err(E::StaleRole);
            }
            let (after_stamp, after) = repo.inner.lock_stage(tx, Some(owner), ContentStage::Level100)?;
            let actual = repo.read_current(tx, owner, trusted.selection.character, after_stamp, &after)?;
            let mut expected_account = current.row.account.clone();
            expected_account.world_revision = world;
            if after_stamp != stamp
                || actual.row.role != current.row.role || actual.row.bytes != current.row.bytes
                || actual.row.account != expected_account || actual.row.entry != current.row.entry
                || actual.row.document != current.row.document || &actual.materials != a
                || before.next_id != after.next_id || before.accounts != after.accounts
                || before.entry != after.entry || before.caller_roles != after.caller_roles
            {
                return Err(E::InvalidRecord);
            }
            Ok(actual)
        })
    }
}

fn parse_original_exchange(body: &[u8]) -> Result<SharedMaterialKind, E> {
    if body.len() != 17 || body[16] != 0 {
        return Err(E::StageUnsupportedScope);
    }
    let word = |offset: usize| {
        u32::from_le_bytes(
            body[offset..offset + 4]
                .try_into()
                .expect("fixed checked length"),
        )
    };
    if word(4) != 1 || word(8) != 15 || word(12) != 2 {
        return Err(E::StageUnsupportedScope);
    }
    match SharedMaterialKind::from_item(word(0)) {
        Some(
            kind @ (SharedMaterialKind::Cube3033
            | SharedMaterialKind::Cube3034
            | SharedMaterialKind::Cube3035
            | SharedMaterialKind::Cube3036),
        ) => Ok(kind),
        _ => Err(E::StageUnsupportedScope),
    }
}
