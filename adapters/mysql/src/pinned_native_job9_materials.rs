//! Actual fresh schema15 account material authority, not a live game or a migration.
//! Existing original role codec and realm lock are the only authorities.
use super::super::super::{CurrentPinnedRole, MysqlPinnedSkillError as E};
use super::super::{CurrentJob9Payload, LockedRealm};
use super::{
    MysqlPinnedJob9QuestRepository, MysqlPinnedJob9StageRepository, PinnedSkillNamespace,
    SyntheticMysqlPinnedSkillConfig,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_shared_materials::{
        SharedMaterialBalances, SharedMaterialKind, SharedMaterialRow, SharedMaterialScope,
    },
};
use dof100_server::HostContentStageConfig;
use dof100_storage::native_pinned_job9_quest_codec::NativePinnedJob9QuestCodec;
use mysql::{Transaction, prelude::Queryable};
use std::{num::NonZeroU64, path::Path};

/// Explicit isolated fresh schema15. Old namespaces have no material authority.
pub struct SyntheticMysqlPinnedMaterialConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}

impl SyntheticMysqlPinnedMaterialConfig {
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
            PinnedSkillNamespace::Material15,
            socket_dir,
            password,
            generation,
            marker,
            realm,
            profile_id,
        )?;
        inner.requested_stage = Some(requested.requested());
        Ok(Self { inner })
    }
}

/// Same locked account value, scoped to one currently owned role.
/// This observation is not a selected-session lease or a spend authorization.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedMaterialObservation {
    role: CharacterId,
    role_revision: u64,
    balances: SharedMaterialBalances,
}

impl MysqlPinnedMaterialObservation {
    pub fn role(&self) -> CharacterId {
        self.role
    }

    pub fn role_revision(&self) -> u64 {
        self.role_revision
    }

    pub fn balances(&self) -> &SharedMaterialBalances {
        &self.balances
    }
}

impl MysqlPinnedJob9QuestRepository {
    /// No account or material writes occur at open. The existing stage lock
    /// verifies actual native roles, and every provisioned account must have
    /// a complete validated material row, including explicit zero quantities.
    pub fn open_materials(config: SyntheticMysqlPinnedMaterialConfig) -> Result<Self, E> {
        let codec =
            NativePinnedJob9QuestCodec::new(config.inner.generation, config.inner.profile.id())
                .map_err(E::Job9QuestCodec)?;
        let store = Self {
            inner: MysqlPinnedJob9StageRepository::open_inner(config.inner, Some(codec))?,
        };
        store.inner.base.transaction(|tx| {
            let (_, state) = store.inner.lock_stage(tx, None, ContentStage::Level100)?;
            for &caller in state.accounts.keys() {
                read_materials(tx, &state, store.inner.realm(), caller)?;
            }
            Ok(())
        })?;
        Ok(store)
    }

    fn require_material_namespace(&self) -> Result<(), E> {
        if !matches!(
            self.inner.base.config.namespace,
            PinnedSkillNamespace::Material15
                | PinnedSkillNamespace::Combat17
                | PinnedSkillNamespace::FullCombat19
                | PinnedSkillNamespace::StoryClear20
        ) {
            return Err(E::StageUnsupportedScope);
        }
        Ok(())
    }

    /// Trusted internal account identity, same native transaction boundary.
    /// Not callable as an arbitrary client command; no session auth here.
    pub fn observe_account_materials(
        &self,
        caller: AccountId,
    ) -> Result<SharedMaterialBalances, E> {
        self.require_material_namespace()?;
        self.inner.base.transaction(|tx| {
            let (_, state) = self
                .inner
                .lock_stage(tx, Some(caller), ContentStage::Level100)?;
            read_materials(tx, &state, self.inner.realm(), caller)
        })
    }

    /// Owned role projection of the same account row, not a role-side copy.
    pub fn observe_role_materials(
        &self,
        caller: AccountId,
        role: CharacterId,
    ) -> Result<MysqlPinnedMaterialObservation, E> {
        self.require_material_namespace()?;
        self.inner.base.transaction(|tx| {
            let (_, state) = self
                .inner
                .lock_stage(tx, Some(caller), ContentStage::Level100)?;
            let current = state.caller_roles.get(&role).ok_or(E::RoleNotFound)?;
            if current.identity().owner != caller || current.identity().realm != self.inner.realm()
            {
                return Err(E::RoleNotFound);
            }
            Ok(MysqlPinnedMaterialObservation {
                role,
                role_revision: current.revision(),
                balances: read_materials(tx, &state, self.inner.realm(), caller)?,
            })
        })
    }
}

/// The caller has already acquired the authoritative realm lock and for an
/// account request the same caller-account row lock. No second writer or
/// lock order is introduced. Full startup observation only reads under the
/// realm lock, on the existing transaction. Missing or invalid data fails.
pub(in super::super) fn read_materials(
    tx: &mut Transaction<'_>,
    state: &LockedRealm<CurrentJob9Payload>,
    realm: NativeRealmKey,
    owner: AccountId,
) -> Result<SharedMaterialBalances, E> {
    state.observe(realm, owner)?;
    let first: (u64, u64, u64, u64, u64, u64, u64) = tx
        .exec_first_opt(
            "SELECT material_revision,material_3033,material_3034,material_3035,material_3036,material_3037,material_3262 FROM pinned_skill_accounts WHERE realm_id=? AND owner_id=?",
            (realm.get(), owner.get()),
        )
        .map_err(|_| E::Unavailable)?
        .ok_or(E::InvalidRecord)?
        .map_err(|_| E::InvalidRecord)?;
    let souls: (u64, u64, u64, u64, u64, u64) = tx
        .exec_first_opt(
            "SELECT material_10100115,material_10100116,material_10099773,material_10099774,material_10099775,material_10158124 FROM pinned_skill_accounts WHERE realm_id=? AND owner_id=?",
            (realm.get(), owner.get()),
        )
        .map_err(|_| E::Unavailable)?
        .ok_or(E::InvalidRecord)?
        .map_err(|_| E::InvalidRecord)?;
    let quantities = [
        first.1, first.2, first.3, first.4, first.5, first.6, souls.0, souls.1, souls.2, souls.3,
        souls.4, souls.5,
    ];
    let mut i = 0;
    let rows = SharedMaterialKind::ALL.map(|kind| {
        let quantity = quantities[i];
        i += 1;
        SharedMaterialRow {
            item: kind.item(),
            quantity,
        }
    });
    SharedMaterialBalances::restore_complete(
        SharedMaterialScope {
            realm,
            owner,
            revision: first.0,
        },
        &rows,
    )
    .map_err(|_| E::InvalidRecord)
}
