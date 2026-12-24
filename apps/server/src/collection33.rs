//! 仅原版普通搜集 C33 已验证只读分支，不实施对话、手入、任务状态或触发。
use crate::{ErrorCode, NativeCollectionQuestState, NativeCollectionService};
use dof100_domain::AccountId;
use dof100_storage::{CharacterRepository, CharacterVersion};
use dof100_wire::{QuestTrigger33Reply, QuestTrigger33Request};

/// 不扩展至可能落入剧情触发分支的其他搜集任务。
pub const SUPPORTED_COLLECTION33_QUESTS: [u16; 4] = [649, 650, 676, 677];

/// 必须由可信宿主确定当前选角和实际普通只读分支，不能从报文自报身份。
/// 当前尚无真实宿主；绑定同一角色版本和具体任务，排除特殊/剧情触发。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TrustedCollection33Context<'a> {
    pub current_player: bool,
    pub ordinary_collection_quest: Option<u16>,
    pub state: NativeCollectionQuestState<'a>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Collection33Progress {
    pub version: CharacterVersion,
    pub reply: QuestTrigger33Reply,
}

pub struct Collection33Service<'a, R> {
    collection: NativeCollectionService<'a, R>,
}

impl<'a, R: CharacterRepository> Collection33Service<'a, R> {
    pub fn new(store: &'a R) -> Self {
        Self {
            collection: NativeCollectionService::new(store),
        }
    }

    /// 只读取真实当前快照，复用原版材料/金币/锁/接受与前置核验。
    /// 错误不擅自映射为任意 C33 失败回包；无保存或任何网络输出。
    pub fn inspect_trusted(
        &self,
        caller: AccountId,
        expected: CharacterVersion,
        context: TrustedCollection33Context<'_>,
        body: &[u8],
    ) -> Result<Collection33Progress, ErrorCode> {
        if !context.current_player
            || caller != expected.owner
            || context.state.version.owner != caller
            || context.state.version.id != expected.id
        {
            return Err(ErrorCode::CharacterUnavailable);
        }
        if context.state.version.revision != expected.revision {
            return Err(ErrorCode::Conflict);
        }
        let request =
            QuestTrigger33Request::decode(body).map_err(|_| ErrorCode::InvalidCommand)?;
        let quest = request.quest_id();
        if context.ordinary_collection_quest != Some(quest)
            || !SUPPORTED_COLLECTION33_QUESTS.contains(&quest)
        {
            return Err(ErrorCode::Unavailable);
        }
        let report = self
            .collection
            .inspect_trusted(caller, expected, context.state, quest)?;
        Ok(Collection33Progress {
            version: report.version,
            reply: QuestTrigger33Reply::Progress {
                quest_id: report.quest,
                progress: report.missing_mask,
            },
        })
    }
}
