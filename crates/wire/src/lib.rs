//! C# dev 帧布局、业务消息体和实际流式传输。
//! native_transport 对齐 Wire.cs 的登录/频道普通帧与压缩标记；身份验证由上层完成。
//! 原有 transport API 保留其普通离线范围，供既有业务合同使用。
use std::{error::Error, fmt};

mod native_transport;
mod transport;
pub use native_transport::{
    NativeClientPacket, NativeServerWriter, decode_native_client_packet,
    encode_native_server_packet, read_native_client_packet,
};
pub use transport::{
    CheckedFrame, CheckedOwnedFrame, FrameAssembler, check_exact, check_prefix, checksum,
    encode_c19_fixture, encode_inventory_frame, encode_server_body_frame,
};

mod inventory_sync;
pub use inventory_sync::{InventoryNotification, InventoryRow153, MainBag13, ROW_LENGTH};

mod move_itemspace;
pub use move_itemspace::{MoveItemspaceReply, MoveItemspaceRequest, MovePosition};

pub const MAX_FRAME_LENGTH: usize = 1_048_576;
pub const CLIENT_HEADER_LENGTH: usize = 13;
pub const SERVER_HEADER_LENGTH: usize = 16;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    ClientToServer,
    ServerToClient,
}
impl Direction {
    pub fn header_len(self) -> usize {
        match self {
            Self::ClientToServer => CLIENT_HEADER_LENGTH,
            Self::ServerToClient => SERVER_HEADER_LENGTH,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MessageKey {
    pub class: u8,
    pub opcode: u16,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WireError {
    NeedMore { total: usize },
    InvalidLength,
    FrameTooLarge,
    TrailingBytes,
    UnsupportedDirection,
    UnsupportedMessage,
    UnsupportedExtension,
    InvalidBodyLength,
    InvalidBodyValue,
    InvalidChecksum,
    StreamPoisoned,
    StreamClosed,
}
impl fmt::Display for WireError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "frame layout: {self:?}")
    }
}
impl Error for WireError {}

/// 未验证帧视图：范围和长度有效，但绝不表示校验或身份认证通过。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnverifiedFrame<'a> {
    direction: Direction,
    key: MessageKey,
    sequence: u16,
    integrity_field: [u8; 4],
    extension: &'a [u8],
    body: &'a [u8],
}

impl<'a> UnverifiedFrame<'a> {
    pub fn direction(self) -> Direction {
        self.direction
    }
    pub fn key(self) -> MessageKey {
        self.key
    }
    pub fn sequence(self) -> u16 {
        self.sequence
    }
    /// 仅原始字节，不计算、不验证、不作为信任凭据。
    pub fn integrity_field(self) -> [u8; 4] {
        self.integrity_field
    }
    pub fn extension(self) -> &'a [u8] {
        self.extension
    }
    pub fn body(self) -> &'a [u8] {
        self.body
    }

    /// C19 客户端请求仅按方向、opcode 和精确长度识别；基线未约束客户端 class。
    pub fn inspect_move_itemspace(self) -> Result<MoveItemspaceRequest, WireError> {
        if self.direction != Direction::ClientToServer {
            return Err(WireError::UnsupportedDirection);
        }
        if self.key.opcode != 19 {
            return Err(WireError::UnsupportedMessage);
        }
        MoveItemspaceRequest::decode(self.body)
    }

    /// 仅观察普通未压缩 N13 主背包和限定 N14 单行通知。
    pub fn inspect_inventory_notification(self) -> Result<InventoryNotification, WireError> {
        if self.direction != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if self.extension != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        InventoryNotification::decode(self.key, self.body)
    }

    /// 只按观察到的 C# 普通未压缩消息体布局检查，不执行任何游戏行为。
    pub fn inspect_supported_server_body(self) -> Result<ServerBody, WireError> {
        if self.direction != Direction::ServerToClient {
            return Err(WireError::UnsupportedDirection);
        }
        if self.extension != [0, 0, 0] {
            return Err(WireError::UnsupportedExtension);
        }
        ServerBody::decode(self.key, self.body)
    }
}

// 共享前缀校验：流式装配器与原借用解析器严格相同的方向/长度界限。
fn declared_length(direction: Direction, bytes: &[u8]) -> Result<usize, WireError> {
    if bytes.len() < 7 {
        return Err(WireError::NeedMore { total: 7 });
    }
    let signed = i32::from_le_bytes(bytes[3..7].try_into().expect("fixed prefix"));
    let total = usize::try_from(signed).map_err(|_| WireError::InvalidLength)?;
    if total < direction.header_len() {
        return Err(WireError::InvalidLength);
    }
    if total > MAX_FRAME_LENGTH {
        return Err(WireError::FrameTooLarge);
    }
    Ok(total)
}

/// 解析一帧并返回未消费后缀；借用原数据，绝不按不可信长度分配内存。
/// 若输入不足，报告本次至少需要的总长度，调用者不可将部分数据交给业务。
pub fn parse_prefix(
    direction: Direction,
    bytes: &[u8],
) -> Result<(UnverifiedFrame<'_>, &[u8]), WireError> {
    let total = declared_length(direction, bytes)?;
    let header = direction.header_len();
    if bytes.len() < total {
        return Err(WireError::NeedMore { total });
    }
    let (frame, remaining) = bytes.split_at(total);
    let key = MessageKey {
        class: frame[0],
        opcode: u16::from_le_bytes(frame[1..3].try_into().expect("fixed opcode")),
    };
    let sequence = u16::from_le_bytes(frame[11..13].try_into().expect("fixed sequence"));
    let integrity_field = frame[7..11].try_into().expect("fixed integrity field");
    Ok((
        UnverifiedFrame {
            direction,
            key,
            sequence,
            integrity_field,
            extension: &frame[13..header],
            body: &frame[header..],
        },
        remaining,
    ))
}

/// 只接受恰好一帧；禁止把多帧或尾部字节静默吞掉。
pub fn parse_exact(direction: Direction, bytes: &[u8]) -> Result<UnverifiedFrame<'_>, WireError> {
    let (frame, remaining) = parse_prefix(direction, bytes)?;
    if !remaining.is_empty() {
        return Err(WireError::TrailingBytes);
    }
    Ok(frame)
}

/// C# 固定基线的已核对普通服务端消息体。
/// 任务 ACK 仅表示观察到的成功消息体形状；绝不代表任务已授权或提交。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerBody {
    Fatigue { used: u16, limit: u16 },
    QuestAccepted { quest_id: u16 },
    QuestGivenUp { quest_id: u16 },
    MoveItemspace(MoveItemspaceReply),
}

impl ServerBody {
    pub fn key(self) -> MessageKey {
        match self {
            Self::Fatigue { .. } => MessageKey {
                class: 0,
                opcode: 36,
            },
            Self::QuestAccepted { .. } => MessageKey {
                class: 1,
                opcode: 31,
            },
            Self::MoveItemspace(_) => MessageKey {
                class: 1,
                opcode: 19,
            },
            Self::QuestGivenUp { .. } => MessageKey {
                class: 1,
                opcode: 32,
            },
        }
    }

    /// 仅编码消息体，不生成完整帧或校验字段。
    pub fn encode(self) -> Vec<u8> {
        match self {
            Self::MoveItemspace(reply) => reply.encode(),
            Self::Fatigue { used, limit } => {
                let mut body = vec![0; 10];
                body[..2].copy_from_slice(&used.to_le_bytes());
                body[2..4].copy_from_slice(&limit.to_le_bytes());
                body
            }
            Self::QuestAccepted { quest_id } => {
                let mut body = vec![1, 0, 0, 1, 0, 0, 0, 0];
                body[1..3].copy_from_slice(&quest_id.to_le_bytes());
                body
            }
            Self::QuestGivenUp { quest_id } => {
                let mut body = vec![1, 0, 0];
                body[1..3].copy_from_slice(&quest_id.to_le_bytes());
                body
            }
        }
    }

    /// 对照当前已观察到的消息体子集，其他类型及保留字节拒绝。
    pub fn decode(key: MessageKey, body: &[u8]) -> Result<Self, WireError> {
        match (key.class, key.opcode) {
            (1, 19) => MoveItemspaceReply::decode(body).map(Self::MoveItemspace),
            (0, 36) => {
                if body.len() != 10 {
                    return Err(WireError::InvalidBodyLength);
                }
                if body[4..] != [0; 6] {
                    return Err(WireError::InvalidBodyValue);
                }
                Ok(Self::Fatigue {
                    used: u16::from_le_bytes([body[0], body[1]]),
                    limit: u16::from_le_bytes([body[2], body[3]]),
                })
            }
            (1, 31) => {
                if body.len() != 8 {
                    return Err(WireError::InvalidBodyLength);
                }
                if body[0] != 1 || body[3] != 1 || body[4..] != [0; 4] {
                    return Err(WireError::InvalidBodyValue);
                }
                Ok(Self::QuestAccepted {
                    quest_id: u16::from_le_bytes([body[1], body[2]]),
                })
            }
            (1, 32) => {
                if body.len() != 3 {
                    return Err(WireError::InvalidBodyLength);
                }
                if body[0] != 1 {
                    return Err(WireError::InvalidBodyValue);
                }
                Ok(Self::QuestGivenUp {
                    quest_id: u16::from_le_bytes([body[1], body[2]]),
                })
            }
            _ => Err(WireError::UnsupportedMessage),
        }
    }
}

mod roger_production;
pub use roger_production::{
    Production25Accepted, Production25Debit, Production25Reply, Production25Request,
    ROGER_PRODUCTION_REPLY_KEY,
};

mod account_cargo;
pub use account_cargo::{
    ACCOUNT_CARGO13_KEY, ACCOUNT_CARGO305_REPLY_KEY, AccountCargo305Reply, AccountCargo305Request,
    InitialAccountCargo13,
};

mod seria_shop;
pub use seria_shop::{SERIA21_REPLY_KEY, Seria21Accepted, Seria21Reply, Seria21Request};

mod emblem;
pub use emblem::{
    EMBLEM907, EMBLEM908, Emblem907Entry, Emblem907Remaining, EmblemReply, EmblemRequest,
};

mod quest_command;
pub use quest_command::{
    QUEST_ACCEPT31, QUEST_GIVEUP32, QuestCommandReply, QuestCommandRequest, QuestRejectCode,
};

mod gold_wallet;
pub use gold_wallet::{GOLD_WALLET14_KEY, GoldWallet14};

mod battle_pass_projection;
pub use battle_pass_projection::{
    BATTLE_PASS1850_BYTES, BATTLE_PASS1850_KEY, BATTLE_PASS1851_BYTES, BATTLE_PASS1851_KEY,
    BattlePass1851Row, OrdinaryBattlePass1850, OrdinaryBattlePass1851,
};

mod account_cargo_expansion;
pub use account_cargo_expansion::{
    ACCOUNT_CARGO306_REPLY_KEY, AccountCargo306Reply, AccountCargo306Request,
};

mod active_quest561;
pub use active_quest561::{ACTIVE_QUEST561_KEY, ActiveQuest561, ActiveQuest561Row};

mod quest_trigger33;
pub use quest_trigger33::{QUEST_TRIGGER33_REPLY_KEY, QuestTrigger33Reply, QuestTrigger33Request};

mod battle_pass1767;
pub use battle_pass1767::{
    BATTLE_PASS1767_REPLY_KEY, BattlePass1767Intent, BattlePass1767Payload, BattlePass1767Reply,
    BattlePass1767Request,
};

mod native_creation5;
pub use native_creation5::{NativeCreation5Accepted, NativeCreation5Reply, NativeCreation5Request};

mod native_roster2;
pub use native_roster2::{NATIVE_ROSTER2_KEY, NativeRoster2, NativeRoster2Row};

mod native_selection4;
pub use native_selection4::{
    NATIVE_SELECTION4_NO_PERK_BYTES, NATIVE_SELECTION4_REPLY_KEY, NativeSelection4Refusal,
    NativeSelection4Request, OrdinarySelection4Facts, PreparedOrdinarySelection4Body,
};

mod native_selection_parts;
pub use native_selection_parts::{
    ACCOUNT_TUTORIAL715_KEY, INFORM_NOTICES426_KEY, NativeSelectionListError,
    NativeSelectionStaticPart, PreparedAccountTutorial715, PreparedInformNotices426,
};

mod native_selection_legacy;
pub use native_selection_legacy::{
    LEGACY_PREMIUM1755_BYTES, LEGACY_PREMIUM1755_KEY, NATIVE_SELECTION4_LEGACY_BYTES,
    PreparedLegacyPremium1755, PreparedOrdinaryLegacySelection4Body,
};

mod native_town_self;
pub use native_town_self::{
    NATIVE_AREA_USERS_SELF24_BYTES, NATIVE_AREA_USERS_SELF24_KEY, NATIVE_USER_AREA23_BYTES,
    NATIVE_USER_AREA23_KEY, OrdinaryTownSelfFacts, PreparedOrdinaryTownSelf,
};

mod native_skill_panel19;
pub use native_skill_panel19::{
    NATIVE_SKILL_PANEL19_KEY, NativeSkillPanel19Row, OrdinarySkillPanel19Facts,
    PreparedOrdinarySkillPanel19,
};

mod native_entry_quest_view;
pub use native_entry_quest_view::{
    NATIVE_AVAILABLE_QUEST21_KEY, NATIVE_SELECT_COMPLETE124_KEY, NATIVE_STORY_DIGEST1370_KEY,
    OrdinaryEntryQuestFacts, PreparedOrdinaryEntryQuestView,
};

mod native_legacy_pc_claims;
pub use native_legacy_pc_claims::{
    LEGACY_PC_LOGIN1505_KEY, LEGACY_PC_RENTAL1740_KEY, LEGACY_PC_RENTALBOX1627_KEY,
    LegacyPcClaimScope, ObservedLegacyPcClaims, OrdinaryLegacyPcClaimFacts,
    PreparedLegacyPcClaimStatus,
};

mod quest_finish34;
pub use quest_finish34::{
    ObservedOrdinaryQuestFinish34, PreparedOrdinaryQuestFinish34Body, QUEST_FINISH34_REPLY_KEY,
    QuestFinish34Refusal, QuestFinish34Request,
};

mod town_area36;
pub use town_area36::{
    PreparedTownArea36NoSelectionRefusal, TOWN_AREA36, TOWN_AREA36_NO_SELECTION_REPLY_KEY,
    TownArea36Request, TownArea36SelectionObservation,
};

mod native_tutorial_exit42;
pub use native_tutorial_exit42::{
    NATIVE_TUTORIAL_EXIT42_REPLY_KEY, NativeTutorialExit42Request, ObservedOrdinaryTutorialExit42,
    PreparedOrdinaryTutorialExit42Body,
};

mod native_story_room45;
pub use native_story_room45::{
    NATIVE_STORY_ROOM45_REPLY_KEY, NativeStoryRoom45Request, NativeStoryRoom45Transition,
    ObservedNativeStoryCellMove45, PreparedNativeStoryCellMove45Body,
};

mod native_story_load37;
pub use native_story_load37::{
    NATIVE_STORY_LOAD37_REPLY_KEY, NATIVE_STORY_READY30_KEY, NativeStoryLoad37Request,
    NativeStoryLoadRoom37, NativeStoryLoadScope37, ObservedNativeStoryLoad37,
    PreparedNativeStoryLoad37Parts,
};

mod native_story_entry16;
pub use native_story_entry16::{
    NATIVE_STORY_ENTRY16_REPLY_KEY, NativeStoryEntry16Request, ObservedNativeStoryEntry16,
    PreparedNativeStoryEntry16Body,
};

mod native_story_death39;
pub use native_story_death39::{
    NATIVE_STORY_DEATH39_BYTES, NativeStoryDeath39Request, has_native_quest_object39_shape,
};

mod native_story_result46;
pub use native_story_result46::{
    NATIVE_STORY_PLAY_RESULT34_KEY, NativeStoryResult46Request, NativeStoryResultScope46,
    ObservedNativeStoryResult46, PreparedNativeStoryPlayResult34,
};

mod native_fixed_material_rows;
pub use native_fixed_material_rows::{
    FixedMaterialProjectionScope, NATIVE_FIXED_MATERIAL_WIRE_SLOTS, PreparedFixedMaterialBagRows,
};

mod native_disassembly_request;
pub use native_disassembly_request::{NativeDisassemblyKind, NativeDisassemblyRequest};

mod native_disassembly_reply_shape;
pub use native_disassembly_reply_shape::{
    NativeDisassemblyGrantRow, NativeDisassemblyReplyShape, NativeOwnMachineReplyFields,
};

mod native_ground_pickup;
pub use native_ground_pickup::{
    GROUND_PICKUP39_KEY, GROUND_PICKUP43_REPLY_KEY, GroundPickup39Fields, GroundPickup39Shape,
    GroundPickup43ReplyShape, GroundPickup43Request,
};

mod native_ground_death_shape;
pub use native_ground_death_shape::{
    GROUND_DEATH38_KEY, GROUND_DEATH38_SCENE_ROW_BYTES, GroundDeath38Row, GroundDeath38Shape,
};

mod native_return7;
pub use native_return7::{NATIVE_RETURN7_REPLY_KEY, NativeReturn7ReplyShape, NativeReturn7Request};

mod native_login_layout;
pub use native_login_layout::{NativeLogin1Layout, NativeLogin585Layout};

mod native_selector15;
pub use native_selector15::{
    NATIVE_SELECTOR15_REPLY_KEY, NativeSelector15ReplyShape, NativeSelector15Request,
};

mod native_selector27;
pub use native_selector27::{NATIVE_SELECTOR27_KEY, NativeSelector27ExcludedShape};

mod native_story_terminal31;
pub use native_story_terminal31::{
    NATIVE_STORY_TERMINAL31_KEY, NativeStoryTerminal31Shape, ObservedNativeStoryTerminal31,
};

mod native_story_free_card_exit;
pub use native_story_free_card_exit::{
    NATIVE_FREE_CARD71_REPLY_KEY, NATIVE_STORY_EXIT42_REPLY_KEY, NativeFreeCard71ReplyShape,
    NativeFreeCard71RunScope, NativeStoryExit42ReplyShape, ObservedCommittedFreeCard71Data,
    ObservedSoloStoryFreeCardExit, ObservedSoloStoryReturn42, PreparedNativeFreeCard71,
};

mod native_quest_finish34_reply_shape;
pub use native_quest_finish34_reply_shape::OrdinaryQuestFinish34ReplyShape;

mod native_kiri_first_reply_shape;
pub use native_kiri_first_reply_shape::{
    NATIVE_KIRI_FIRST_ACK80_KEY, NATIVE_KIRI_FIRST_FAIL19_BODY, NativeKiriFirstReplyFacts,
    NativeKiriFirstReplyPosition, NativeKiriFirstReplyShape,
};

mod native_experience37_shape;
pub use native_experience37_shape::{
    NATIVE_EXPERIENCE37_KEY, NativeExperience37Shape, ObservedNativeExperience37,
    PreparedNativeExperience37,
};

mod native_story_clear46_data;
pub use native_story_clear46_data::{
    NATIVE_STORY_CLEAR_FATIGUE36_KEY, NATIVE_STORY_CLEAR_REWARD35_KEY,
    ObservedOrdinaryStoryCardRound46, ObservedOrdinaryStoryClear46Data,
    PreparedOrdinaryStoryClear46Data,
};

mod native_adventure_progress1337;
pub use native_adventure_progress1337::{
    AdventureProgress1337Scope, NATIVE_ADVENTURE_PROGRESS1337_KEY, ObservedAdventureProgress1337,
    PreparedAdventureProgress1337,
};

mod native_free_card71_request;
pub use native_free_card71_request::{NATIVE_FREE_CARD71_REQUEST_OPCODE, NativeFreeCard71Request};

mod native_ordinary_repair_reply_shape;
pub use native_ordinary_repair_reply_shape::{
    NATIVE_ORDINARY_REPAIR_ACK23_KEY, NATIVE_ORDINARY_REPAIR_FAIL17_BODY,
    NativeOrdinaryRepairReplyFacts, NativeOrdinaryRepairReplyShape,
    NativeOrdinaryRepairReplyTarget,
};

mod native_original_base_stats;
pub use native_original_base_stats::{
    NATIVE_BASE_STATS_BYTES, NativeBaseStatsError, NativeOriginalBaseStats,
};
