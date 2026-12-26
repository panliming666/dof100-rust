//! Isolated schema16 source-proven starter move and disassembly.
//! This is not a live client service or authenticated selected-role lease.
use super::quest::read_materials;
use super::{
    CurrentJob9Payload, CurrentPinnedRole, E, Job9CurrentRow, LockedRealm,
    MysqlPinnedJob9CreationSelection, MysqlPinnedJob9StageRepository, PinnedSkillNamespace,
    StageStamp, SyntheticMysqlPinnedSkillConfig,
};
use dof100_domain::{
    AccountId, CharacterId, NativeRealmKey,
    content_stage::ContentStage,
    native_birth_item_ledger::BirthEquipmentInstance,
    native_disassembly_activity::{
        ActivitySnapshotCompleteness, ClosedDisassemblyActivityWitness,
        DisassemblyActivityObservation, DisassemblyActivityStamp, OriginalActivitySwitch,
        prove_closed_disassembly_activities,
    },
    native_shared_materials::{SharedMaterialBalances, SharedMaterialKind},
    native_starter_move::StarterMoveRequest,
};
use dof100_server::HostContentStageConfig;
use dof100_storage::{
    native_pinned_job9_consumed_codec::ValidatedNativePinnedJob9Consumed,
    native_pinned_job9_starter_disassembly::{
        StarterDisassemblyMaterialDelta, TrustedNativeStarterDisassembly,
        TrustedStarterDisassemblyRoll, plan_native_job9_starter_disassembly,
    },
    native_pinned_job9_town_move_codec::{
        TrustedNativeJob9TownMove, ValidatedNativePinnedJob9TownMove,
    },
    native_pinned_live_codec::NativePinnedLiveSelection,
};
use mysql::{Transaction, prelude::Queryable};
use std::{num::NonZeroU64, path::Path};

#[path = "pinned_native_job9_seria_material.rs"]
mod seria_material;
pub use seria_material::{
    MysqlPinnedJob9SeriaMaterialRepository, SyntheticMysqlPinnedSeriaMaterialConfig,
    TrustedSyntheticSeriaMaterialExchange,
};

pub struct SyntheticMysqlPinnedDisassemblyConfig {
    inner: SyntheticMysqlPinnedSkillConfig,
}

impl SyntheticMysqlPinnedDisassemblyConfig {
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
            PinnedSkillNamespace::Disassembly16,
            socket_dir,
            password,
            generation,
            marker,
            realm,
            profile_id,
        )?;
        inner.requested_stage = Some(ContentStage::Level100);
        Ok(Self { inner })
    }
}

pub struct MysqlPinnedJob9DisassemblyRepository {
    inner: MysqlPinnedJob9StageRepository,
}

/// Actual scoped transaction read, no duplicate account pool inside role bytes.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MysqlPinnedStarterMaterialCurrent {
    row: Job9CurrentRow,
    materials: SharedMaterialBalances,
}
impl MysqlPinnedStarterMaterialCurrent {
    pub fn role_revision(&self) -> u64 {
        self.row.role.revision()
    }
    pub fn equipment(&self) -> &[BirthEquipmentInstance] {
        // This dedicated namespace only decodes its three legacy current
        // variants. NPD2 current gear is not a legacy starter slice.
        match &self.row.role {
            CurrentJob9Payload::Tutorial(role) => role.live_starter().instances(),
            CurrentJob9Payload::Moved(role) => role.live_starter().instances(),
            CurrentJob9Payload::Consumed(role) => role.remaining(),
            _ => unreachable!("checked isolated disassembly role"),
        }
    }
    pub fn materials(&self) -> &SharedMaterialBalances {
        &self.materials
    }
    pub fn moved(&self) -> Option<&ValidatedNativePinnedJob9TownMove> {
        match &self.row.role {
            CurrentJob9Payload::Moved(role) => Some(role),
            _ => None,
        }
    }
    pub fn consumed(&self) -> Option<&ValidatedNativePinnedJob9Consumed> {
        match &self.row.role {
            CurrentJob9Payload::Consumed(role) => Some(role),
            _ => None,
        }
    }
}

/// Original successful C26 body paired with the same actual committed
/// result. No public constructor, no construction from a reopened role,
/// and no network publication. The repository returns it only after COMMIT.
#[derive(Debug)]
pub struct MysqlPinnedStarterDisassemblyReceipt {
    current: MysqlPinnedStarterMaterialCurrent,
    ack_body: [u8; 28],
}

impl MysqlPinnedStarterDisassemblyReceipt {
    pub fn current(&self) -> &MysqlPinnedStarterMaterialCurrent {
        &self.current
    }

    /// Body of class1/op26 only. The original subsequent N13 inventory
    /// notification is a separate publication and is not prepared here.
    pub fn ack_body(&self) -> &[u8; 28] {
        &self.ack_body
    }
}

// The exact ordinary list0, one shoulder bag9, tool=FFFF success shape.
// Source order comes from committed deltas, not sorted balance quantities.
fn prepare_starter_ack(earned: [StarterDisassemblyMaterialDelta; 2]) -> Result<[u8; 28], E> {
    if earned[0].kind != SharedMaterialKind::ColorlessCube
        || !(5..=10).contains(&earned[0].quantity)
        || earned[1].kind != SharedMaterialKind::CommonSoul
        || earned[1].quantity != 1
    {
        return Err(E::InvalidRecord);
    }
    let mut body = [0u8; 28];
    body[..8].copy_from_slice(&[1, 1, 9, 0, 0, 255, 255, 2]);
    for (i, row) in earned.into_iter().enumerate() {
        let offset = 8 + 10 * i;
        body[offset..offset + 2].copy_from_slice(&row.kind.slot().to_le_bytes());
        body[offset + 2..offset + 6].copy_from_slice(&row.kind.item().to_le_bytes());
        body[offset + 6..offset + 10].copy_from_slice(&row.quantity.to_le_bytes());
    }
    Ok(body)
}

/// Repo-bound synthetic host selection. This is not authenticated C4 or an
/// owner generation lease. The test host issues one ordinary current role
/// at a time. No constructor from raw client information.
pub struct SyntheticSqlStarterSelection<'a> {
    repository: &'a MysqlPinnedJob9DisassemblyRepository,
    current: MysqlPinnedStarterMaterialCurrent,
    generation: NonZeroU64,
}

impl MysqlPinnedJob9DisassemblyRepository {
    pub fn open(config: SyntheticMysqlPinnedDisassemblyConfig) -> Result<Self, E> {
        // Scope dedicated to pre-quest starter path; NPQ1/NPQ2 not created.
        let inner = MysqlPinnedJob9StageRepository::open_inner(config.inner, None)?;
        inner.base.transaction(|tx| {
            let (_, state) = inner.lock_stage(tx, None, ContentStage::Level100)?;
            for &owner in state.accounts.keys() {
                read_materials(tx, &state, inner.realm(), owner)?;
            }
            read_activity_rows(tx, inner.realm())?;
            Ok(())
        })?;
        Ok(Self { inner })
    }

    /// Existing isolated fixture birth/tutorial path; no synthetic state reset.
    pub fn stage_fixture(&self) -> &MysqlPinnedJob9StageRepository {
        &self.inner
    }

    pub fn observe_role(
        &self,
        owner: AccountId,
        id: CharacterId,
    ) -> Result<MysqlPinnedStarterMaterialCurrent, E> {
        self.inner.base.transaction(|tx| {
            let (stamp, state) = self
                .inner
                .lock_stage(tx, Some(owner), ContentStage::Level100)?;
            self.read_current(tx, owner, id, stamp, &state)
        })
    }

    fn read_current(
        &self,
        tx: &mut Transaction<'_>,
        owner: AccountId,
        id: CharacterId,
        stamp: StageStamp,
        state: &LockedRealm<CurrentJob9Payload>,
    ) -> Result<MysqlPinnedStarterMaterialCurrent, E> {
        let row = self.inner.read_current_any(tx, owner, id, stamp, state)?;
        if !matches!(
            &row.role,
            CurrentJob9Payload::Tutorial(_)
                | CurrentJob9Payload::Moved(_)
                | CurrentJob9Payload::Consumed(_)
        ) {
            return Err(E::InvalidRecord);
        }
        Ok(MysqlPinnedStarterMaterialCurrent {
            row,
            materials: read_materials(tx, state, self.inner.realm(), owner)?,
        })
    }

    pub fn observe_selection<'a>(
        &'a self,
        owner: AccountId,
        issued: &MysqlPinnedJob9CreationSelection<'a>,
        index: u16,
        selected: NativePinnedLiveSelection,
        generation: NonZeroU64,
    ) -> Result<SyntheticSqlStarterSelection<'a>, E> {
        self.inner.base.transaction(|tx| {
            let (stamp, state, _) = self.inner.check_creation(tx, owner, issued)?;
            let roster = state.live_roster(self.inner.realm(), owner)?;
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
            let current = self.read_current(tx, owner, selected.character, stamp, &state)?;
            match &current.row.role {
                CurrentJob9Payload::Tutorial(role)
                    if role.revision() == 24 && role.tutorial_finished() => {}
                CurrentJob9Payload::Moved(_) => {}
                _ => return Err(E::StageUnsupportedScope),
            }
            Ok(SyntheticSqlStarterSelection {
                repository: self,
                current,
                generation,
            })
        })
    }

    fn check_current(
        &self,
        tx: &mut Transaction<'_>,
        selected: &SyntheticSqlStarterSelection<'_>,
        selection: NativePinnedLiveSelection,
        generation: NonZeroU64,
    ) -> Result<
        (
            StageStamp,
            LockedRealm<CurrentJob9Payload>,
            MysqlPinnedStarterMaterialCurrent,
        ),
        E,
    > {
        if !std::ptr::eq(self, selected.repository)
            || generation != selected.generation
            || selection.realm != self.inner.realm()
            || selection.owner != selected.current.row.account.owner
            || selection.character != selected.current.row.role.identity().id
            || selection.expected_role_revision != selected.current.role_revision()
        {
            return Err(E::WrongRepository);
        }
        let (stamp, state) =
            self.inner
                .lock_stage(tx, Some(selection.owner), ContentStage::Level100)?;
        let current = self.read_current(tx, selection.owner, selection.character, stamp, &state)?;
        if current != selected.current || current.row.entry.role_record().revision() != 0 {
            return Err(E::StaleRole);
        }
        Ok((stamp, state, current))
    }

    /// Actual source C19 typed move (request decoded by trusted fixture).
    /// Successful result is returned only after the existing SQL COMMIT.
    pub fn move_starter(
        &self,
        selected: &SyntheticSqlStarterSelection<'_>,
        trusted: TrustedNativeJob9TownMove,
        request: StarterMoveRequest,
    ) -> Result<MysqlPinnedStarterMaterialCurrent, E> {
        self.inner.base.transaction(|tx| {
            let (stamp, before, current) = self.check_current(
                tx,
                selected,
                trusted.selection,
                trusted.selection_generation,
            )?;
            let CurrentJob9Payload::Tutorial(role) = &current.row.role else {
                return Err(E::StaleRole);
            };
            let codecs = self
                .inner
                .disassembly_codecs
                .as_ref()
                .ok_or(E::StageUnsupportedScope)?;
            let pending = codecs
                .0
                .plan(&current.row.bytes, role, trusted, request)
                .map_err(|_| E::InvalidRecord)?;
            let expected_role = CurrentJob9Payload::Moved(Box::new(pending.after().clone()));
            self.commit_role(
                tx,
                stamp,
                &before,
                &current,
                pending.after_bytes(),
                &expected_role,
                &current.materials,
            )
        })
    }

    /// One proven ordinary C26 route. Earned quantities are generated by the
    /// trusted server fixture, never read from the client body. No arbitrary
    /// pool credit or active activity mutation; active/unknown effects reject.
    pub fn disassemble_starter(
        &self,
        selected: &SyntheticSqlStarterSelection<'_>,
        trusted: TrustedNativeStarterDisassembly,
        body: &[u8],
        roll: TrustedStarterDisassemblyRoll,
    ) -> Result<MysqlPinnedStarterDisassemblyReceipt, E> {
        self.inner.base.transaction(|tx| {
            let (stamp, before, current) = self.check_current(tx, selected, trusted.selection, trusted.selection_generation)?;
            let CurrentJob9Payload::Moved(role) = &current.row.role else { return Err(E::StaleRole); };
            let codecs = self.inner.disassembly_codecs.as_ref().ok_or(E::StageUnsupportedScope)?;
            let activity = read_closed_activity(tx, self.inner.realm())?;
            let plan = plan_native_job9_starter_disassembly(&codecs.0, &current.row.bytes, role, &current.materials, trusted, body, roll)
                .map_err(|_| E::InvalidRecord)?;
            let prepared = codecs.1.prepare(&plan, &activity, activity.stamp()).map_err(|_| E::InvalidRecord)?;
            let a = plan.materials_after();
            let b = plan.materials_before();
            tx.exec_drop(
                "UPDATE pinned_skill_accounts SET material_revision=?,material_3037=?,material_10100115=? WHERE realm_id=? AND owner_id=? AND material_revision=? AND material_3037=? AND material_10100115=?",
                (a.scope().revision, a.quantity(SharedMaterialKind::ColorlessCube), a.quantity(SharedMaterialKind::CommonSoul),
                 self.inner.realm().get(), trusted.selection.owner.get(), b.scope().revision,
                 b.quantity(SharedMaterialKind::ColorlessCube), b.quantity(SharedMaterialKind::CommonSoul))
            ).map_err(|_| E::Unavailable)?;
            if tx.affected_rows() != 1 { return Err(E::StaleRole); }
            let expected_role = CurrentJob9Payload::Consumed(Box::new(prepared.current().clone()));
            let committed = self.commit_role(tx, stamp, &before, &current, prepared.bytes(), &expected_role, a)?;
            if read_closed_activity(tx, self.inner.realm())? != activity { return Err(E::StaleRole); }
            let evidence = committed.consumed().ok_or(E::InvalidRecord)?.receipt_evidence();
            if evidence.earned != *plan.earned()
                || evidence.material_before != b.scope()
                || evidence.material_after != committed.materials.scope()
                || evidence.earned.iter().any(|row| {
                    committed.materials.quantity(row.kind).checked_sub(current.materials.quantity(row.kind))
                        != Some(row.quantity)
                })
            {
                return Err(E::InvalidRecord);
            }
            // This receipt remains local to the transaction until the
            // actual database COMMIT succeeds; errors cannot return it.
            let ack_body = prepare_starter_ack(evidence.earned)?;
            Ok(MysqlPinnedStarterDisassemblyReceipt { current: committed, ack_body })
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn commit_role(
        &self,
        tx: &mut Transaction<'_>,
        stamp: StageStamp,
        before: &LockedRealm<CurrentJob9Payload>,
        current: &MysqlPinnedStarterMaterialCurrent,
        bytes: &[u8],
        expected_role: &CurrentJob9Payload,
        materials: &SharedMaterialBalances,
    ) -> Result<MysqlPinnedStarterMaterialCurrent, E> {
        let id = current.row.role.identity().id;
        let owner = current.row.account.owner;
        let world = before.revision.checked_add(1).ok_or(E::InvalidRecord)?;
        if current.role_revision().checked_add(1) != Some(expected_role.revision()) {
            return Err(E::InvalidRecord);
        }
        tx.exec_drop(
            "UPDATE pinned_skill_roles SET role_revision=?,live_payload=? WHERE realm_id=? AND owner_id=? AND role_id=? AND role_revision=? AND live_payload=?",
            (expected_role.revision(), bytes, self.inner.realm().get(), owner.get(), id.get(), current.role_revision(), current.row.bytes.as_slice())
        ).map_err(|_| E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::StaleRole);
        }
        tx.exec_drop(
            "UPDATE pinned_skill_realms SET world_revision=? WHERE realm_id=? AND world_revision=? AND next_id=? AND content_stage=? AND stage_revision=?",
            (world, self.inner.realm().get(), before.revision, before.next_id, stamp.stage.max_level(), stamp.revision)
        ).map_err(|_| E::Unavailable)?;
        if tx.affected_rows() != 1 {
            return Err(E::StaleRole);
        }
        let (after_stamp, after) =
            self.inner
                .lock_stage(tx, Some(owner), ContentStage::Level100)?;
        let actual = self.read_current(tx, owner, id, after_stamp, &after)?;
        let mut expected_account = current.row.account.clone();
        expected_account.world_revision = world;
        if after_stamp != stamp
            || &actual.row.role != expected_role
            || actual.row.bytes != bytes
            || actual.row.account != expected_account
            || actual.row.entry != current.row.entry
            || actual.row.document != current.row.document
            || &actual.materials != materials
            || before.next_id != after.next_id
            || before.accounts != after.accounts
            || before.entry != after.entry
            || before
                .caller_roles
                .iter()
                .any(|(other, role)| *other != id && after.caller_roles.get(other) != Some(role))
        {
            return Err(E::InvalidRecord);
        }
        Ok(actual)
    }
}

fn read_activity_rows(
    tx: &mut Transaction<'_>,
    realm: NativeRealmKey,
) -> Result<(DisassemblyActivityStamp, bool, Vec<OriginalActivitySwitch>), E> {
    let (revision, master, declared): (u64, u8, u32) = tx.exec_first_opt(
        "SELECT revision,master_enabled,declared_count FROM pinned_skill_disassembly_activity WHERE realm_id=? FOR SHARE",
        (realm.get(),)
    ).map_err(|_| E::Unavailable)?.ok_or(E::InvalidRecord)?.map_err(|_| E::InvalidRecord)?;
    let raw: Vec<(u16, u8)> = tx.exec(
        "SELECT activity_id,enabled FROM pinned_skill_disassembly_switches WHERE realm_id=? ORDER BY activity_id FOR SHARE",
        (realm.get(),)
    ).map_err(|_| E::Unavailable)?;
    if master > 1
        || declared != 2
        || raw.len() != 2
        || raw[0].0 != 389
        || raw[1].0 != 2520
        || raw.iter().any(|row| row.1 > 1)
    {
        return Err(E::InvalidRecord);
    }
    let stamp = DisassemblyActivityStamp {
        realm,
        stage: ContentStage::Level100,
        revision,
    };
    let switches = raw
        .into_iter()
        .map(|(id, enabled)| OriginalActivitySwitch {
            id,
            enabled: enabled == 1,
        })
        .collect();
    Ok((stamp, master == 1, switches))
}
fn read_closed_activity(
    tx: &mut Transaction<'_>,
    realm: NativeRealmKey,
) -> Result<ClosedDisassemblyActivityWitness, E> {
    let (stamp, master_enabled, switches) = read_activity_rows(tx, realm)?;
    prove_closed_disassembly_activities(
        DisassemblyActivityObservation {
            stamp,
            completeness: ActivitySnapshotCompleteness::VerifiedComplete,
            master_enabled,
            switches: &switches,
        },
        stamp,
    )
    .map_err(|_| E::StageUnsupportedScope)
}

#[cfg(test)]
mod starter_ack_tests {
    use super::*;

    fn earned(colorless: u32) -> [StarterDisassemblyMaterialDelta; 2] {
        [
            StarterDisassemblyMaterialDelta {
                kind: SharedMaterialKind::ColorlessCube,
                quantity: colorless,
            },
            StarterDisassemblyMaterialDelta {
                kind: SharedMaterialKind::CommonSoul,
                quantity: 1,
            },
        ]
    }

    #[test]
    fn exact_starter_ack_all_original_quantities_and_actual_oracle() {
        // Actual C# oracle run51752406356/job159988107667: observed
        // 9 is a single draw, not a constant reward.
        let observed = [
            1, 1, 9, 0, 0, 255, 255, 2, 0x6f, 1, 0xdd, 0x0b, 0, 0, 9, 0, 0, 0, 0x71, 1, 0x93, 0x1d,
            0x9a, 0, 1, 0, 0, 0,
        ];
        assert_eq!(prepare_starter_ack(earned(9)).unwrap(), observed);
        for quantity in 5u32..=10 {
            let mut expected = observed;
            expected[14..18].copy_from_slice(&quantity.to_le_bytes());
            assert_eq!(prepare_starter_ack(earned(quantity)).unwrap(), expected);
        }
    }

    #[test]
    fn rejects_non_source_grants_without_synthesizing_receipt() {
        for quantity in [0, 4, 11, u32::MAX] {
            assert!(prepare_starter_ack(earned(quantity)).is_err());
        }
        let mut wrong = earned(5);
        wrong.swap(0, 1);
        assert!(prepare_starter_ack(wrong).is_err());
        wrong = earned(5);
        wrong[1].quantity = 2;
        assert!(prepare_starter_ack(wrong).is_err());
        wrong = earned(5);
        wrong[1].kind = SharedMaterialKind::EpicSoul;
        assert!(prepare_starter_ack(wrong).is_err());
    }
}
