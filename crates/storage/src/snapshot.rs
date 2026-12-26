//! 独立 Rust 角色快照格式 V5，兼容读取 V1–V4；缺少原版阵营状态时逐字保留 V4。不是 C# JSON 格式或 MySQL 协议。
use crate::VersionedCharacter;
use dof100_domain::{
    AccountId, Character, CharacterId, EquipmentInstance, FatigueDay, FatigueState, Inventory,
    InventoryRules, ItemId, NativeBagState, NativeStack, NativeTitleInstance, NativeWearState,
    QuestCatalog, QuestId, QuestJournal, QuestProgress,
    native_faction_question::AnswerState,
    native_faction_state::{
        NATIVE_FACTION_MAX_QUEST_ID, NativeFactionSnapshot, NativeFactionState,
    },
};
use std::{error::Error, fmt, num::NonZeroU64};

const MAGIC: &[u8; 4] = b"DRST";
pub const SNAPSHOT_VERSION: u16 = 5;
const LEGACY_WRITE_VERSION: u16 = 4;
pub const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotError {
    TooLarge,
    Truncated,
    InvalidMagic,
    UnsupportedVersion,
    RulesMismatch,
    ChecksumMismatch,
    InvalidState,
    TrailingData,
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "snapshot: {self:?}")
    }
}
impl Error for SnapshotError {}

/// 规则代数由可信部署配置管理；任何规则变动必须变更代数并显式迁移。
pub struct SnapshotCodec<'a> {
    generation: NonZeroU64,
    rules: &'a InventoryRules,
    quests: &'a QuestCatalog,
}

impl<'a> SnapshotCodec<'a> {
    pub fn new(
        generation: NonZeroU64,
        rules: &'a InventoryRules,
        quests: &'a QuestCatalog,
    ) -> Self {
        Self {
            generation,
            rules,
            quests,
        }
    }

    #[cfg(unix)]
    pub(crate) fn generation(&self) -> u64 {
        self.generation.get()
    }

    pub fn encode(&self, row: &VersionedCharacter) -> Result<Vec<u8>, SnapshotError> {
        let state = &row.state;
        // 同样验证写入与恢复规则；禁止生成当前配置自己无法读回的快照。
        state
            .inventory()
            .occupied_slots(self.rules)
            .map_err(|_| SnapshotError::InvalidState)?;
        QuestJournal::restore(
            self.quests,
            state.quests().records(),
            state.quests().consumed_events(),
        )
        .map_err(|_| SnapshotError::InvalidState)?;
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        // Keep the existing byte format for every role without this optional state.
        let version = if state.native_faction().is_some() {
            SNAPSHOT_VERSION
        } else {
            LEGACY_WRITE_VERSION
        };
        out.extend_from_slice(&version.to_le_bytes());
        push_u64(&mut out, self.generation.get());
        push_u64(&mut out, row.revision);
        push_u64(&mut out, state.id().get());
        push_u64(&mut out, state.owner().get());
        out.push(state.level());
        push_u64(&mut out, state.gold());
        let name = state.name().as_bytes();
        push_count(&mut out, name.len())?;
        out.extend_from_slice(name);
        push_count(&mut out, state.inventory().counts().count())?;
        for (id, qty) in state.inventory().counts() {
            ensure_space(&out, 16)?;
            push_u64(&mut out, id.get());
            push_u64(&mut out, qty);
        }
        push_count(&mut out, state.quests().records().count())?;
        for (id, progress) in state.quests().records() {
            ensure_space(&out, 17)?;
            push_u64(&mut out, id.get());
            match progress {
                QuestProgress::Active { next_step } => {
                    out.push(0);
                    push_u64(
                        &mut out,
                        u64::try_from(next_step).map_err(|_| SnapshotError::InvalidState)?,
                    );
                }
                QuestProgress::Completed => {
                    out.push(1);
                    push_u64(&mut out, 0);
                }
            }
        }
        push_count(&mut out, state.quests().consumed_events().count())?;
        for id in state.quests().consumed_events() {
            ensure_space(&out, 8)?;
            push_u64(&mut out, id.get());
        }
        // V2 尾部：可选疲劳状态。旧 V1 不含此字段，读取时保留缺失。
        match state.fatigue() {
            None => {
                ensure_space(&out, 1)?;
                out.push(0);
            }
            Some(fatigue) => {
                ensure_space(&out, if fatigue.day().is_some() { 14 } else { 6 })?;
                out.push(1);
                out.extend_from_slice(&fatigue.limit().to_le_bytes());
                out.extend_from_slice(&fatigue.remaining().to_le_bytes());
                match fatigue.day() {
                    None => out.push(0),
                    Some(day) => {
                        out.push(1);
                        out.extend_from_slice(&day.ordinal().to_le_bytes());
                    }
                }
                push_count(&mut out, fatigue.consumed_entries().count())?;
                for id in fatigue.consumed_entries() {
                    ensure_space(&out, 8)?;
                    push_u64(&mut out, id.get());
                }
            }
        }
        // V3 可选原生槽，旧数据缺失保持 None。
        match state.native_bag() {
            None => {
                ensure_space(&out, 1)?;
                out.push(0);
            }
            Some(native) => {
                native
                    .verify_inventory(state.inventory())
                    .map_err(|_| SnapshotError::InvalidState)?;
                ensure_space(&out, 11)?;
                out.push(1);
                out.extend_from_slice(&native.extra_slots().to_le_bytes());
                push_u64(&mut out, native.next_instance().get());
                push_count(&mut out, native.stacks().len())?;
                for stack in native.stacks() {
                    ensure_space(&out, 18)?;
                    out.extend_from_slice(&stack.slot.to_le_bytes());
                    push_u64(&mut out, stack.item.get());
                    push_u64(&mut out, stack.quantity);
                }
                push_count(&mut out, native.locked_slots().count())?;
                for slot in native.locked_slots() {
                    ensure_space(&out, 2)?;
                    out.extend_from_slice(&slot.to_le_bytes());
                }
                push_count(&mut out, native.equipment_instances().count())?;
                for instance in native.equipment_instances() {
                    ensure_space(&out, 10)?;
                    out.extend_from_slice(&instance.slot.to_le_bytes());
                    push_u64(&mut out, instance.id.get());
                }
            }
        }
        // V4 尾部可选可信称号穿戴状态。V1/V2/V3 未知保留 None。
        match state.native_wear() {
            None => {
                ensure_space(&out, 1)?;
                out.push(0);
            }
            Some(wear) => {
                let bag = state.native_bag().ok_or(SnapshotError::InvalidState)?;
                wear.verify_bag(bag)
                    .map_err(|_| SnapshotError::InvalidState)?;
                ensure_space(&out, 3)?;
                out.push(1);
                out.push(u8::from(wear.locked()));
                match wear.title() {
                    None => out.push(0),
                    Some(title) => {
                        ensure_space(&out, 17)?;
                        out.push(1);
                        push_u64(&mut out, title.item.get());
                        push_u64(&mut out, title.instance.get());
                    }
                }
            }
        }
        // V5 appends only a known native faction state; None remains V4.
        if let Some(faction) = state.native_faction() {
            let faction = faction.snapshot();
            if faction.owner != state.owner() || faction.character != state.id() {
                return Err(SnapshotError::InvalidState);
            }
            encode_faction(&mut out, faction)?;
        }
        // CRC32 只用于检测意外损坏，不是认证或加密。
        let checksum = crc32(&out);
        out.extend_from_slice(&checksum.to_le_bytes());
        Ok(out)
    }

    pub fn decode(&self, bytes: &[u8]) -> Result<VersionedCharacter, SnapshotError> {
        if bytes.len() > MAX_SNAPSHOT_BYTES {
            return Err(SnapshotError::TooLarge);
        }
        let payload_len = bytes.len().checked_sub(4).ok_or(SnapshotError::Truncated)?;
        let (payload, check) = bytes.split_at(payload_len);
        if crc32(payload)
            != u32::from_le_bytes(check.try_into().map_err(|_| SnapshotError::Truncated)?)
        {
            return Err(SnapshotError::ChecksumMismatch);
        }
        let mut input = Reader(payload);
        if input.take(4)? != MAGIC {
            return Err(SnapshotError::InvalidMagic);
        }
        let version = u16::from_le_bytes(input.array()?);
        if !matches!(version, 1 | 2 | 3 | 4 | SNAPSHOT_VERSION) {
            return Err(SnapshotError::UnsupportedVersion);
        }
        if input.u64()? != self.generation.get() {
            return Err(SnapshotError::RulesMismatch);
        }
        let revision = input.u64()?;
        let id = CharacterId::new(input.u64()?).map_err(|_| SnapshotError::InvalidState)?;
        let owner = AccountId::new(input.u64()?).map_err(|_| SnapshotError::InvalidState)?;
        let level = input.byte()?;
        let gold = input.u64()?;
        let name_len = input.count(1)?;
        let name =
            std::str::from_utf8(input.take(name_len)?).map_err(|_| SnapshotError::InvalidState)?;
        let mut counts = Vec::new();
        for _ in 0..input.count(16)? {
            let id = ItemId::new(input.u64()?).map_err(|_| SnapshotError::InvalidState)?;
            counts.push((id, input.u64()?));
        }
        let mut records = Vec::new();
        for _ in 0..input.count(17)? {
            let id = QuestId::new(input.u64()?).map_err(|_| SnapshotError::InvalidState)?;
            let tag = input.byte()?;
            let step = input.u64()?;
            let progress = match tag {
                0 => QuestProgress::Active {
                    next_step: usize::try_from(step).map_err(|_| SnapshotError::InvalidState)?,
                },
                1 if step == 0 => QuestProgress::Completed,
                _ => return Err(SnapshotError::InvalidState),
            };
            records.push((id, progress));
        }
        let mut events = Vec::new();
        for _ in 0..input.count(8)? {
            events.push(NonZeroU64::new(input.u64()?).ok_or(SnapshotError::InvalidState)?);
        }
        let fatigue = if version == 1 {
            None
        } else {
            match input.byte()? {
                0 => None,
                1 => {
                    let limit = u16::from_le_bytes(input.array()?);
                    let remaining = u16::from_le_bytes(input.array()?);
                    let day = match input.byte()? {
                        0 => None,
                        1 => Some(FatigueDay::from_ordinal(i64::from_le_bytes(input.array()?))),
                        _ => return Err(SnapshotError::InvalidState),
                    };
                    let mut entries = Vec::new();
                    for _ in 0..input.count(8)? {
                        entries.push(
                            NonZeroU64::new(input.u64()?).ok_or(SnapshotError::InvalidState)?,
                        );
                    }
                    Some(
                        FatigueState::restore(limit, remaining, day, entries)
                            .map_err(|_| SnapshotError::InvalidState)?,
                    )
                }
                _ => return Err(SnapshotError::InvalidState),
            }
        };
        let native = if version < 3 {
            None
        } else {
            match input.byte()? {
                0 => None,
                1 => {
                    let extra = u16::from_le_bytes(input.array()?);
                    let next = NonZeroU64::new(input.u64()?).ok_or(SnapshotError::InvalidState)?;
                    let mut stacks = Vec::new();
                    for _ in 0..input.count(18)? {
                        stacks.push(NativeStack {
                            slot: u16::from_le_bytes(input.array()?),
                            item: ItemId::new(input.u64()?)
                                .map_err(|_| SnapshotError::InvalidState)?,
                            quantity: input.u64()?,
                        });
                    }
                    let mut locks = Vec::new();
                    for _ in 0..input.count(2)? {
                        locks.push(u16::from_le_bytes(input.array()?));
                    }
                    let mut instances = Vec::new();
                    for _ in 0..input.count(10)? {
                        instances.push(EquipmentInstance {
                            slot: u16::from_le_bytes(input.array()?),
                            id: NonZeroU64::new(input.u64()?).ok_or(SnapshotError::InvalidState)?,
                        });
                    }
                    Some(
                        NativeBagState::restore(extra, stacks, locks, instances, next)
                            .map_err(|_| SnapshotError::InvalidState)?,
                    )
                }
                _ => return Err(SnapshotError::InvalidState),
            }
        };
        let wear = if version < 4 {
            None
        } else {
            match input.byte()? {
                0 => None,
                1 => {
                    let locked = match input.byte()? {
                        0 => false,
                        1 => true,
                        _ => return Err(SnapshotError::InvalidState),
                    };
                    let title = match input.byte()? {
                        0 => None,
                        1 => Some(NativeTitleInstance {
                            item: ItemId::new(input.u64()?)
                                .map_err(|_| SnapshotError::InvalidState)?,
                            instance: NonZeroU64::new(input.u64()?)
                                .ok_or(SnapshotError::InvalidState)?,
                        }),
                        _ => return Err(SnapshotError::InvalidState),
                    };
                    Some(
                        NativeWearState::restore(title, locked)
                            .map_err(|_| SnapshotError::InvalidState)?,
                    )
                }
                _ => return Err(SnapshotError::InvalidState),
            }
        };
        let faction = if version < 5 {
            None
        } else {
            Some(decode_faction(&mut input, owner, id)?)
        };
        if !input.0.is_empty() {
            return Err(SnapshotError::TrailingData);
        }
        let inventory =
            Inventory::from_counts(self.rules, counts).map_err(|_| SnapshotError::InvalidState)?;
        let quests = QuestJournal::restore(self.quests, records, events)
            .map_err(|_| SnapshotError::InvalidState)?;
        let mut state =
            Character::restore_with_inventory(id, owner, name.to_owned(), level, gold, inventory)
                .map_err(|_| SnapshotError::InvalidState)?
                .with_restored_quests(quests);
        if let Some(fatigue) = fatigue {
            state
                .initialize_fatigue(fatigue)
                .map_err(|_| SnapshotError::InvalidState)?;
        }
        if let Some(native) = native {
            state
                .initialize_native_bag(native)
                .map_err(|_| SnapshotError::InvalidState)?;
        }
        if let Some(wear) = wear {
            state
                .initialize_native_wear(wear)
                .map_err(|_| SnapshotError::InvalidState)?;
        }
        if let Some(faction) = faction {
            state
                .initialize_native_faction(faction)
                .map_err(|_| SnapshotError::InvalidState)?;
        }
        Ok(VersionedCharacter { state, revision })
    }
}

fn encode_faction(out: &mut Vec<u8>, faction: &NativeFactionSnapshot) -> Result<(), SnapshotError> {
    ensure_space(out, 3)?;
    // V5's presence tag must be 1; a missing state uses canonical V4.
    out.extend_from_slice(&[1, faction.job, faction.grow_type]);
    for ids in [&faction.accepted, &faction.completed] {
        push_count(out, ids.len())?;
        for id in ids {
            ensure_space(out, 2)?;
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
    match faction.prior_choice {
        None => {
            ensure_space(out, 1)?;
            out.push(0);
        }
        Some(id) => {
            ensure_space(out, 3)?;
            out.push(1);
            out.extend_from_slice(&id.to_le_bytes());
        }
    }
    for answer in [faction.question_3868, faction.question_3869] {
        ensure_space(out, 3)?;
        match answer.answer {
            None => out.push(0),
            Some(value) => out.extend_from_slice(&[1, value]),
        }
        out.push(u8::from(answer.ready));
    }
    Ok(())
}

fn decode_faction(
    input: &mut Reader<'_>,
    owner: AccountId,
    character: CharacterId,
) -> Result<NativeFactionState, SnapshotError> {
    if input.byte()? != 1 {
        return Err(SnapshotError::InvalidState);
    }
    let job = input.byte()?;
    let grow_type = input.byte()?;
    fn quest_ids(input: &mut Reader<'_>) -> Result<Vec<u16>, SnapshotError> {
        let count = input.count(2)?;
        if count > usize::from(NATIVE_FACTION_MAX_QUEST_ID) {
            return Err(SnapshotError::InvalidState);
        }
        let mut ids = Vec::with_capacity(count);
        for _ in 0..count {
            ids.push(u16::from_le_bytes(input.array()?));
        }
        Ok(ids)
    }
    let accepted = quest_ids(input)?;
    let completed = quest_ids(input)?;
    let prior_choice = match input.byte()? {
        0 => None,
        1 => Some(u16::from_le_bytes(input.array()?)),
        _ => return Err(SnapshotError::InvalidState),
    };
    fn answer(input: &mut Reader<'_>) -> Result<AnswerState, SnapshotError> {
        let answer = match input.byte()? {
            0 => None,
            1 => Some(input.byte()?),
            _ => return Err(SnapshotError::InvalidState),
        };
        let ready = match input.byte()? {
            0 => false,
            1 => true,
            _ => return Err(SnapshotError::InvalidState),
        };
        Ok(AnswerState { answer, ready })
    }
    let question_3868 = answer(input)?;
    let question_3869 = answer(input)?;
    NativeFactionState::restore(NativeFactionSnapshot {
        owner,
        character,
        job,
        grow_type,
        accepted,
        completed,
        prior_choice,
        question_3868,
        question_3869,
    })
    .map_err(|_| SnapshotError::InvalidState)
}

fn ensure_space(out: &[u8], extra: usize) -> Result<(), SnapshotError> {
    if out.len() > MAX_SNAPSHOT_BYTES - 4 - extra {
        return Err(SnapshotError::TooLarge);
    }
    Ok(())
}
fn push_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}
fn push_count(out: &mut Vec<u8>, count: usize) -> Result<(), SnapshotError> {
    ensure_space(out, 4)?;
    out.extend_from_slice(
        &u32::try_from(count)
            .map_err(|_| SnapshotError::TooLarge)?
            .to_le_bytes(),
    );
    Ok(())
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, len: usize) -> Result<&'a [u8], SnapshotError> {
        let (head, tail) = self
            .0
            .split_at_checked(len)
            .ok_or(SnapshotError::Truncated)?;
        self.0 = tail;
        Ok(head)
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], SnapshotError> {
        self.take(N)?
            .try_into()
            .map_err(|_| SnapshotError::Truncated)
    }
    fn byte(&mut self) -> Result<u8, SnapshotError> {
        Ok(self.array::<1>()?[0])
    }
    fn u64(&mut self) -> Result<u64, SnapshotError> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn count(&mut self, min_size: usize) -> Result<usize, SnapshotError> {
        let n = u32::from_le_bytes(self.array()?) as usize;
        if n > self.0.len() / min_size {
            return Err(SnapshotError::Truncated);
        }
        Ok(n)
    }
}

pub(crate) fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn crc32_standard_check_value() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
    }
}

#[cfg(test)]
mod codec_tests {
    use super::*;
    use dof100_domain::{ItemChange, QuestDefinition, QuestSignal, QuestStep, VerifiedQuestEvent};

    fn nz(n: u64) -> NonZeroU64 {
        NonZeroU64::new(n).unwrap()
    }
    fn item(n: u64) -> ItemId {
        ItemId::new(n).unwrap()
    }
    fn quest(n: u64) -> QuestId {
        QuestId::new(n).unwrap()
    }
    fn signal() -> QuestSignal {
        QuestSignal::NpcDialogue(nz(1))
    }
    fn rules() -> InventoryRules {
        InventoryRules::new(2, [(item(1), 5), (item(2), 5)]).unwrap()
    }
    fn catalog() -> QuestCatalog {
        let step = QuestStep {
            signal: signal(),
            materials: vec![],
            rewards: vec![(item(2), 1)],
            reward_gold: 3,
        };
        QuestCatalog::new([
            QuestDefinition {
                id: quest(1),
                prerequisites: vec![],
                steps: vec![step.clone()],
            },
            QuestDefinition {
                id: quest(2),
                prerequisites: vec![quest(1)],
                steps: vec![step.clone(), step],
            },
        ])
        .unwrap()
    }
    fn row(rules: &InventoryRules, catalog: &QuestCatalog) -> VersionedCharacter {
        let mut state = Character::restore(
            CharacterId::new(7).unwrap(),
            AccountId::new(5).unwrap(),
            "合成存档".into(),
            42,
            100,
        )
        .unwrap();
        state
            .apply_inventory_batch(
                rules,
                &[ItemChange::Grant {
                    item: item(1),
                    quantity: 5,
                }],
            )
            .unwrap();
        state.start_quest(catalog, quest(1)).unwrap();
        state
            .advance_quest(
                catalog,
                rules,
                quest(1),
                0,
                VerifiedQuestEvent {
                    id: nz(10),
                    signal: signal(),
                },
            )
            .unwrap();
        state.start_quest(catalog, quest(2)).unwrap();
        state
            .advance_quest(
                catalog,
                rules,
                quest(2),
                0,
                VerifiedQuestEvent {
                    id: nz(11),
                    signal: signal(),
                },
            )
            .unwrap();
        VersionedCharacter {
            state,
            revision: 99,
        }
    }
    fn recheck(bytes: &mut [u8]) {
        let p = bytes.len() - 4;
        let crc = crc32(&bytes[..p]);
        bytes[p..].copy_from_slice(&crc.to_le_bytes());
    }

    #[test]
    fn full_roundtrip_preserves_progress_events_assets_and_revision() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let original = row(&rules, &catalog);
        let bytes = codec.encode(&original).unwrap();
        let mut recovered = codec.decode(&bytes).unwrap();
        assert_eq!(recovered, original);
        assert_eq!(codec.encode(&recovered).unwrap(), bytes);
        assert_eq!(
            recovered.state.advance_quest(
                &catalog,
                &rules,
                quest(2),
                1,
                VerifiedQuestEvent {
                    id: nz(10),
                    signal: signal()
                }
            ),
            Err(dof100_domain::QuestError::DuplicateEvent)
        );
        recovered
            .state
            .advance_quest(
                &catalog,
                &rules,
                quest(2),
                1,
                VerifiedQuestEvent {
                    id: nz(12),
                    signal: signal(),
                },
            )
            .unwrap();
        assert_eq!(
            recovered.state.quests().progress(quest(2)),
            Some(QuestProgress::Completed)
        );
    }

    #[test]
    fn undated_optional_snapshot_fills_exact_byte_budget() {
        // Single-byte synthetic name, empty quests, and no native tails.
        // 64-byte prefix + 16 bytes per item + 10 undated fatigue bytes
        // + two absent-tail tags + four CRC bytes = exactly 16 MiB.
        const ITEMS: u32 = 1_048_571;
        assert_eq!(64 + 16 * ITEMS as usize + 10 + 2 + 4, MAX_SNAPSHOT_BYTES);
        let counts = || (1..=u64::from(ITEMS)).map(|id| (item(id), 1));
        let rules = InventoryRules::new(ITEMS, counts()).unwrap();
        let catalog = QuestCatalog::new([]).unwrap();
        let inventory = Inventory::from_counts(&rules, counts()).unwrap();
        let mut state = Character::restore_with_inventory(
            CharacterId::new(1).unwrap(),
            AccountId::new(2).unwrap(),
            "x".into(),
            1,
            0,
            inventory,
        )
        .unwrap();
        state
            .initialize_fatigue(FatigueState::restore(156, 12, None, []).unwrap())
            .unwrap();
        let row = VersionedCharacter { state, revision: 1 };
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let bytes = codec.encode(&row).expect("legal exact 16 MiB snapshot");
        assert_eq!(bytes.len(), MAX_SNAPSHOT_BYTES);
        assert_eq!(&bytes[4..6], &LEGACY_WRITE_VERSION.to_le_bytes());
        let recovered = codec.decode(&bytes).unwrap();
        assert!(
            recovered == row,
            "exact-budget snapshot differs after decoding"
        );
        println!(
            "exact synthetic snapshot: {} bytes, roundtrip equal",
            bytes.len()
        );
    }

    #[test]
    fn damaged_truncated_trailing_and_oversized_bytes_fail() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let bytes = codec.encode(&row(&rules, &catalog)).unwrap();
        for cut in 0..bytes.len() {
            assert!(codec.decode(&bytes[..cut]).is_err(), "truncation at {cut}");
        }
        for index in 0..bytes.len() {
            let mut damaged = bytes.clone();
            damaged[index] ^= 1;
            assert_eq!(codec.decode(&damaged), Err(SnapshotError::ChecksumMismatch));
        }
        let mut extra = bytes[..bytes.len() - 4].to_vec();
        extra.extend_from_slice(&[1, 0, 0, 0, 0]);
        recheck(&mut extra);
        assert_eq!(codec.decode(&extra), Err(SnapshotError::TrailingData));
        assert_eq!(
            codec.decode(&vec![0; MAX_SNAPSHOT_BYTES + 1]),
            Err(SnapshotError::TooLarge)
        );
    }

    #[test]
    fn unsupported_version_wrong_rules_and_magic_fail_even_with_valid_checksum() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let bytes = codec.encode(&row(&rules, &catalog)).unwrap();
        let mut invalid = bytes.clone();
        invalid[4..6].copy_from_slice(&6_u16.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(
            codec.decode(&invalid),
            Err(SnapshotError::UnsupportedVersion)
        );
        let mut invalid = bytes.clone();
        invalid[0] = b'X';
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidMagic));
        let other = SnapshotCodec::new(nz(2), &rules, &catalog);
        assert_eq!(other.decode(&bytes), Err(SnapshotError::RulesMismatch));
    }

    #[test]
    fn valid_checksum_does_not_bypass_domain_validation_or_bounds() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let bytes = codec.encode(&row(&rules, &catalog)).unwrap();
        // V1 布局：magic(4), version(2), generation(8), revision(8), id(8), owner(8), level(1), gold(8), name_len(4).
        let mut invalid = bytes.clone();
        invalid[22..30].fill(0);
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut invalid = bytes.clone();
        invalid[38] = 0;
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut invalid = bytes.clone();
        invalid[47..51].copy_from_slice(&u32::MAX.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::Truncated));
        let mut invalid = bytes.clone();
        invalid[51] = 0xff;
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        // 更严格规则不能恢复旧的超容量库存。
        let limited = InventoryRules::new(1, [(item(1), 5), (item(2), 5)]).unwrap();
        let constrained = SnapshotCodec::new(nz(1), &limited, &catalog);
        assert_eq!(constrained.decode(&bytes), Err(SnapshotError::InvalidState));
        assert_eq!(
            constrained.encode(&row(&rules, &catalog)),
            Err(SnapshotError::InvalidState)
        );
    }

    #[test]
    fn quest_restore_rejects_invalid_progress_prerequisite_and_event_log() {
        let c = catalog();
        assert_eq!(
            QuestJournal::restore(&c, [(quest(1), QuestProgress::Active { next_step: 1 })], []),
            Err(dof100_domain::QuestError::InvalidJournal)
        );
        assert_eq!(
            QuestJournal::restore(&c, [(quest(2), QuestProgress::Active { next_step: 0 })], []),
            Err(dof100_domain::QuestError::InvalidJournal)
        );
        assert_eq!(
            QuestJournal::restore(&c, [(quest(1), QuestProgress::Completed)], []),
            Err(dof100_domain::QuestError::InvalidJournal)
        );
        assert_eq!(
            QuestJournal::restore(&c, [(quest(1), QuestProgress::Completed)], [nz(1), nz(1)]),
            Err(dof100_domain::QuestError::InvalidJournal)
        );
    }

    #[test]
    fn v1_read_migrates_without_implicit_fatigue_refill_and_preserves_all_assets() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let row = row(&rules, &catalog);
        let mut v1 = codec.encode(&row).unwrap();
        let tail = v1.len() - 7;
        assert_eq!(&v1[tail..tail + 3], &[0, 0, 0]);
        v1.drain(tail..tail + 3); // V1 无疲劳、原生槽和穿戴可选标签。
        v1[4..6].copy_from_slice(&1_u16.to_le_bytes());
        recheck(&mut v1);
        assert_eq!(codec.decode(&v1).unwrap(), row);
        assert_eq!(codec.decode(&v1).unwrap().state.fatigue(), None);
        let migrated = codec.encode(&codec.decode(&v1).unwrap()).unwrap();
        assert_eq!(&migrated[4..6], &4_u16.to_le_bytes());
        assert_eq!(codec.decode(&migrated).unwrap(), row);
    }

    #[test]
    fn v2_fatigue_roundtrip_and_invalid_fields_are_rejected() {
        let rules = rules();
        let catalog = catalog();
        let codec = SnapshotCodec::new(nz(1), &rules, &catalog);
        let mut original = row(&rules, &catalog);
        original
            .state
            .initialize_fatigue(
                FatigueState::restore(156, 25, Some(FatigueDay::from_ordinal(-1)), [nz(1), nz(2)])
                    .unwrap(),
            )
            .unwrap();
        let bytes = codec.encode(&original).unwrap();
        assert_eq!(codec.decode(&bytes).unwrap(), original);
        let mut v2 = bytes.clone();
        let tag = v2.len() - 6;
        assert_eq!(&v2[tag..tag + 2], &[0, 0]);
        v2.drain(tag..tag + 2);
        v2[4..6].copy_from_slice(&2_u16.to_le_bytes());
        recheck(&mut v2);
        let recovered = codec.decode(&v2).unwrap();
        assert_eq!(recovered, original);
        assert_eq!(recovered.state.native_bag(), None);
        // 1 tag + 2 limit + 2 remaining + 1 day tag + 8 day + 4 count + 16 ids.
        let start = bytes.len() - 4 - 34 - 2; // V4 缺省原生槽和穿戴标签。
        let mut invalid = bytes.clone();
        invalid[start + 3..start + 5].copy_from_slice(&157_u16.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut invalid = bytes.clone();
        invalid[start + 5] = 2;
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut invalid = bytes.clone();
        invalid[start + 26..start + 34].copy_from_slice(&1_u64.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut undated = row(&rules, &catalog);
        undated
            .state
            .initialize_fatigue(FatigueState::restore(156, 12, None, []).unwrap())
            .unwrap();
        assert_eq!(
            codec.decode(&codec.encode(&undated).unwrap()).unwrap(),
            undated
        );
    }

    #[test]
    fn v3_native_slots_locks_instances_roundtrip_and_mutated_data_rejected() {
        let item = ItemId::new(400330062).unwrap();
        let rules = InventoryRules::new(4, [(item, 1)]).unwrap();
        let quests = QuestCatalog::new([]).unwrap();
        let codec = SnapshotCodec::new(nz(1), &rules, &quests);
        let inventory = Inventory::from_counts(&rules, [(item, 1)]).unwrap();
        let mut state = Character::restore_with_inventory(
            CharacterId::new(1).unwrap(),
            AccountId::new(2).unwrap(),
            "原生".into(),
            1,
            42,
            inventory,
        )
        .unwrap();
        state
            .initialize_native_bag(
                NativeBagState::restore(
                    0,
                    vec![NativeStack {
                        slot: 9,
                        item,
                        quantity: 1,
                    }],
                    [9, 10],
                    [EquipmentInstance {
                        slot: 9,
                        id: nz(10),
                    }],
                    nz(11),
                )
                .unwrap(),
            )
            .unwrap();
        let row = VersionedCharacter { state, revision: 3 };
        let bytes = codec.encode(&row).unwrap();
        assert_eq!(codec.decode(&bytes).unwrap(), row);
        let mut v3 = bytes.clone();
        let tag = v3.len() - 5;
        assert_eq!(v3[tag], 0);
        v3.remove(tag);
        v3[4..6].copy_from_slice(&3_u16.to_le_bytes());
        recheck(&mut v3);
        let restored = codec.decode(&v3).unwrap();
        assert_eq!(restored, row);
        assert_eq!(restored.state.native_wear(), None);
        // V3 native tail plus V4 missing-wear byte.
        let start = bytes.len() - 4 - 55 - 1;
        let mut invalid = bytes.clone();
        invalid[start + 11..start + 15].copy_from_slice(&u32::MAX.to_le_bytes()); // corrupt stack count
        recheck(&mut invalid);
        assert!(codec.decode(&invalid).is_err());
        let mut invalid = bytes.clone();
        let index = bytes.len() - 13;
        invalid[index..index + 8].copy_from_slice(&11_u64.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
    }

    #[test]
    fn v4_worn_roundtrip_and_cross_region_duplicate_instance_rejected() {
        let item = ItemId::new(400330062).unwrap();
        let rules = InventoryRules::new(4, [(item, 1)]).unwrap();
        let quests = QuestCatalog::new([]).unwrap();
        let codec = SnapshotCodec::new(nz(1), &rules, &quests);
        let inventory = Inventory::from_counts(&rules, [(item, 1)]).unwrap();
        let mut state = Character::restore_with_inventory(
            CharacterId::new(1).unwrap(),
            AccountId::new(2).unwrap(),
            "称号".into(),
            1,
            42,
            inventory,
        )
        .unwrap();
        state
            .initialize_native_bag(
                NativeBagState::restore(
                    0,
                    vec![NativeStack {
                        slot: 9,
                        item,
                        quantity: 1,
                    }],
                    [9],
                    [EquipmentInstance {
                        slot: 9,
                        id: nz(10),
                    }],
                    nz(11),
                )
                .unwrap(),
            )
            .unwrap();
        state
            .initialize_native_wear(
                NativeWearState::restore(
                    Some(NativeTitleInstance {
                        item,
                        instance: nz(9),
                    }),
                    true,
                )
                .unwrap(),
            )
            .unwrap();
        let row = VersionedCharacter { state, revision: 7 };
        let bytes = codec.encode(&row).unwrap();
        assert_eq!(codec.decode(&bytes).unwrap(), row);
        let mut invalid = bytes.clone();
        let pos = invalid.len() - 12;
        invalid[pos..pos + 8].copy_from_slice(&10_u64.to_le_bytes());
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
        let mut invalid = bytes.clone();
        let pos = invalid.len() - 4 - 19;
        invalid[pos + 1] = 2;
        recheck(&mut invalid);
        assert_eq!(codec.decode(&invalid), Err(SnapshotError::InvalidState));
    }
}
