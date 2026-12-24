//! C21/C25 实际提交后的限定 N561 只读规划，不提供网络路由。
use crate::{
    AWAKENING_MATERIAL_GATES, CommittedRogerProduction, CommittedSeria21, ErrorCode,
    NativeCollectionQuestState,
    SUPPORTED_NATIVE_COLLECTION_QUESTS, TrustedAwakeningMaterialState,
    native_awakening_materials::inspect_awakening_snapshot,
    native_collection::inspect_collection_snapshot,
};
use dof100_domain::AccountId;
use dof100_storage::{CharacterRepository, CharacterVersion, VersionedCharacter};
use dof100_wire::{ActiveQuest561, ActiveQuest561Row};

/// 仅由可信原版任务子系统提供完整的原始和有效接受集合及完成记录。
/// complete 是外部可信完整性声明；当前 Rust 合成 QuestJournal 无法证明全集。
/// 不允许从客户端请求构造该输入。限定范围仅支持全部为普通搜集任务的会话。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedActiveQuest561<'a> {
    pub version: CharacterVersion,
    pub complete: bool,
    pub accepted: &'a [u16],
    pub effective_accepted: &'a [u16],
    pub effective_completed: &'a [u16],
}

/// 从真实同版角色读取所有已支持任务的原版 progress mask。
/// 单次只读快照，未知/混合/过滤集合不发布部分结果；没有任何保存或发送。
pub struct ActiveQuest561Service<'a, R> {
    store: &'a R,
}

impl<'a, R: CharacterRepository> ActiveQuest561Service<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self { store }
    }

    pub fn plan_after_production_trusted(
        &self,
        caller: AccountId,
        committed: &CommittedRogerProduction,
        evidence: Option<TrustedActiveQuest561<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        self.plan_collection_after_saved(caller, committed.character(), evidence)
    }

    /// Original C21 publishes N561 only for relevant accepted quests. This
    /// narrow contract accepts a complete set of supported collection tasks,
    /// or no accepted tasks (no notification), never a guessed partial list.
    pub fn plan_after_seria_trusted(
        &self,
        caller: AccountId,
        committed: &CommittedSeria21,
        evidence: Option<TrustedActiveQuest561<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        self.plan_collection_after_saved(caller, committed.character(), evidence)
    }

    // Only sealed C21/C25 public entry points may supply this saved row.
    fn plan_collection_after_saved(
        &self,
        caller: AccountId,
        saved: &VersionedCharacter,
        evidence: Option<TrustedActiveQuest561<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        let version = CharacterVersion {
            owner: saved.state.owner(),
            id: saved.state.id(),
            revision: saved.revision,
        };
        if caller != version.owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        let evidence = evidence.ok_or(ErrorCode::Unavailable)?;
        if evidence.version.owner != caller || evidence.version.id != version.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if evidence.version.revision != version.revision {
            return Err(ErrorCode::Conflict);
        }
        if !evidence.complete
            || evidence.accepted.len() > SUPPORTED_NATIVE_COLLECTION_QUESTS.len()
            || evidence.effective_accepted.len() != evidence.accepted.len()
        {
            return Err(ErrorCode::Unavailable);
        }
        // V1 limited contract: raw and effective lists must be the same distinct
        // seven-or-fewer supported quests. Filtered/mixed lists need the real subsystem.
        let mut accepted = evidence.accepted.to_vec();
        accepted.sort_unstable();
        let mut effective = evidence.effective_accepted.to_vec();
        effective.sort_unstable();
        if accepted != effective
            || accepted.windows(2).any(|pair| pair[0] == pair[1])
            || !accepted
                .iter()
                .all(|quest| SUPPORTED_NATIVE_COLLECTION_QUESTS.contains(quest))
        {
            return Err(ErrorCode::Unavailable);
        }
        let row = self.store.load(caller, version.id)?;
        if row.state.owner() != caller || row.state.id() != version.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if &row != saved {
            return Err(ErrorCode::Conflict);
        }
        if accepted.is_empty() {
            // Neither original C21 nor C25 emits N561 when raw accepted is empty.
            return Ok(None);
        }
        let state = NativeCollectionQuestState {
            version,
            accepted: &accepted,
            effective_completed: evidence.effective_completed,
        };
        let mut rows = Vec::with_capacity(accepted.len());
        for &quest in &accepted {
            let report = inspect_collection_snapshot(caller, version, state, quest, &row)?;
            rows.push(ActiveQuest561Row {
                quest,
                progress: report.missing_mask,
            });
        }
        ActiveQuest561::new(rows)
            .map(Some)
            .map_err(|_| ErrorCode::Unavailable)
    }
}

/// The extended post-C21/C25 snapshot still requires complete original active
/// task facts. Job/grow come from the same trusted original role version,
/// not from C21/C25 or an inferred character default.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedActiveQuest561Materials<'a> {
    pub base: TrustedActiveQuest561<'a>,
    pub job: u8,
    pub grow_type: u8,
}

impl<'a, R: CharacterRepository> ActiveQuest561Service<'a, R> {
    /// Compatible new projection: existing seven collection tasks plus at
    /// most one exact first-awakening material objective for the actual job.
    /// No send, quest mutation, fee or reward. Refuse the entire projection
    /// whenever any accepted task cannot be accounted for.
    pub fn plan_materials_after_production_trusted(
        &self,
        caller: AccountId,
        committed: &CommittedRogerProduction,
        evidence: Option<TrustedActiveQuest561Materials<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        self.plan_materials_after_saved(caller, committed.character(), evidence)
    }

    /// Same fully supported ordinary collection set plus at most one exact
    /// first-awakening material objective, from a real C21 saved row.
    pub fn plan_materials_after_seria_trusted(
        &self,
        caller: AccountId,
        committed: &CommittedSeria21,
        evidence: Option<TrustedActiveQuest561Materials<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        self.plan_materials_after_saved(caller, committed.character(), evidence)
    }

    fn plan_materials_after_saved(
        &self,
        caller: AccountId,
        saved: &VersionedCharacter,
        evidence: Option<TrustedActiveQuest561Materials<'_>>,
    ) -> Result<Option<ActiveQuest561>, ErrorCode> {
        let version = CharacterVersion {
            owner: saved.state.owner(),
            id: saved.state.id(),
            revision: saved.revision,
        };
        if caller != version.owner {
            return Err(ErrorCode::CharacterUnavailable);
        }
        let trusted = evidence.ok_or(ErrorCode::Unavailable)?;
        let e = trusted.base;
        if e.version.owner != caller || e.version.id != version.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if e.version.revision != version.revision {
            return Err(ErrorCode::Conflict);
        }
        if !e.complete
            || e.accepted.len() > SUPPORTED_NATIVE_COLLECTION_QUESTS.len() + 1
            || e.effective_accepted.len() != e.accepted.len()
        {
            return Err(ErrorCode::Unavailable);
        }
        let mut accepted = e.accepted.to_vec();
        let mut effective = e.effective_accepted.to_vec();
        accepted.sort_unstable();
        effective.sort_unstable();
        if accepted != effective || accepted.windows(2).any(|pair| pair[0] == pair[1]) {
            return Err(ErrorCode::Unavailable);
        }
        let mut material_count = 0;
        for &quest in &accepted {
            if SUPPORTED_NATIVE_COLLECTION_QUESTS.contains(&quest) {
                continue;
            }
            if !AWAKENING_MATERIAL_GATES
                .iter()
                .any(|gate| gate.quest == quest)
            {
                return Err(ErrorCode::Unavailable);
            }
            material_count += 1;
        }
        if material_count > 1 {
            return Err(ErrorCode::EligibilityRequired);
        }
        let row = self.store.load(caller, version.id)?;
        if row.state.owner() != caller || row.state.id() != version.id {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if &row != saved {
            return Err(ErrorCode::Conflict);
        }
        if accepted.is_empty() {
            return Ok(None);
        }

        let collection = NativeCollectionQuestState {
            version,
            accepted: &accepted,
            effective_completed: e.effective_completed,
        };
        let materials = TrustedAwakeningMaterialState {
            version,
            job: trusted.job,
            grow_type: trusted.grow_type,
            accepted: &accepted,
            effective_completed: e.effective_completed,
        };
        let mut rows = Vec::with_capacity(accepted.len());
        for &quest in &accepted {
            let report = if SUPPORTED_NATIVE_COLLECTION_QUESTS.contains(&quest) {
                inspect_collection_snapshot(caller, version, collection, quest, &row)?
            } else {
                inspect_awakening_snapshot(caller, version, materials, quest, &row)?
            };
            rows.push(ActiveQuest561Row {
                quest,
                progress: report.missing_mask,
            });
        }
        ActiveQuest561::new(rows)
            .map(Some)
            .map_err(|_| ErrorCode::Unavailable)
    }
}
