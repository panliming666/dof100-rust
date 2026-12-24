//! C25 实际提交后的限定 N561 只读规划，不提供网络路由。
use crate::{
    CommittedRogerProduction, ErrorCode, NativeCollectionQuestState,
    SUPPORTED_NATIVE_COLLECTION_QUESTS, native_collection::inspect_collection_snapshot,
};
use dof100_domain::AccountId;
use dof100_storage::{CharacterRepository, CharacterVersion};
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
        let saved = committed.character();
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
            // Original C25 emits no N561 when raw accepted is empty.
            return Ok(None);
        }
        let state = NativeCollectionQuestState {
            version,
            accepted: &accepted,
            effective_completed: evidence.effective_completed,
        };
        let mut rows = Vec::with_capacity(accepted.len());
        for &quest in &accepted {
            let report =
                inspect_collection_snapshot(caller, version, state, quest, &row)?;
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
