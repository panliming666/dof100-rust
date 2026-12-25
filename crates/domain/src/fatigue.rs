//! 固定 C# ffba58d 普通单人一疲劳入口子集；其他入口规则不适用。
use crate::Character;
use std::{
    collections::BTreeSet,
    error::Error,
    fmt,
    num::{NonZeroU32, NonZeroU64},
};

pub const DEFAULT_FATIGUE_LIMIT: u16 = 156;
pub const ORDINARY_ENTRY_COST: u16 = 1;

/// 日界为 UTC+08:00 06:00，即 UTC 前一日 22:00。使用可信服务端时钟。
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct FatigueDay(i64);
impl FatigueDay {
    pub fn from_unix_seconds(seconds: i64) -> Self {
        Self(((i128::from(seconds) + 7200).div_euclid(86400)) as i64)
    }
    pub fn from_ordinal(day: i64) -> Self {
        Self(day)
    }
    pub fn ordinal(self) -> i64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct DungeonId(NonZeroU32);
impl DungeonId {
    pub fn new(id: u32) -> Result<Self, FatigueError> {
        NonZeroU32::new(id)
            .map(Self)
            .ok_or(FatigueError::InvalidState)
    }
}

/// 仅可信配置标记为普通、单人、无额外入口或自动任务条件的副本。
/// 本目录不内置真实副本 ID；调用者仍须先验证场景/角色和业务许可。
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OrdinaryDungeonCatalog {
    supported: BTreeSet<DungeonId>,
}
impl OrdinaryDungeonCatalog {
    pub fn new(entries: impl IntoIterator<Item = DungeonId>) -> Result<Self, FatigueError> {
        let mut supported = BTreeSet::new();
        for id in entries {
            if !supported.insert(id) {
                return Err(FatigueError::InvalidState);
            }
        }
        Ok(Self { supported })
    }
    fn allows(&self, id: DungeonId) -> bool {
        self.supported.contains(&id)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FatigueError {
    InvalidState,
    Uninitialized,
    AlreadyInitialized,
    UnsupportedDungeon,
    InsufficientFatigue,
    DuplicateEntry,
}
impl fmt::Display for FatigueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "ordinary fatigue: {self:?}")
    }
}
impl Error for FatigueError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FatigueState {
    limit: u16,
    remaining: u16,
    day: Option<FatigueDay>,
    consumed_entries: BTreeSet<NonZeroU64>,
}
impl FatigueState {
    /// 仅为新建的合成角色显式初始化，不从缺失的旧存档推断余额。
    pub fn fresh(day: FatigueDay) -> Self {
        Self {
            limit: DEFAULT_FATIGUE_LIMIT,
            remaining: DEFAULT_FATIGUE_LIMIT,
            day: Some(day),
            consumed_entries: BTreeSet::new(),
        }
    }

    /// 已知旧余额、限额和（可缺失的）日期；未知余额必须拒绝而不是补满。
    pub fn restore(
        limit: u16,
        remaining: u16,
        day: Option<FatigueDay>,
        entries: impl IntoIterator<Item = NonZeroU64>,
    ) -> Result<Self, FatigueError> {
        if remaining > limit {
            return Err(FatigueError::InvalidState);
        }
        let mut consumed_entries = BTreeSet::new();
        for event in entries {
            if day.is_none() || !consumed_entries.insert(event) {
                return Err(FatigueError::InvalidState);
            }
        }
        Ok(Self {
            limit,
            remaining,
            day,
            consumed_entries,
        })
    }
    pub fn limit(&self) -> u16 {
        self.limit
    }
    pub fn remaining(&self) -> u16 {
        self.remaining
    }
    pub fn used(&self) -> u16 {
        self.limit - self.remaining
    }
    pub fn day(&self) -> Option<FatigueDay> {
        self.day
    }
    pub fn consumed_entries(&self) -> impl Iterator<Item = NonZeroU64> + '_ {
        self.consumed_entries.iter().copied()
    }

    /// 无日锚只补日期不补余额；日期未来或同日不变，已知更早日期才重置。
    fn normalized(&self, day: FatigueDay) -> (u16, Option<FatigueDay>) {
        match self.day {
            None => (self.remaining, Some(day)),
            Some(previous) if previous < day => (self.limit, Some(day)),
            _ => (self.remaining, self.day),
        }
    }

    pub(crate) fn refresh(&mut self, day: FatigueDay) -> bool {
        let (remaining, day) = self.normalized(day);
        let changed = (remaining, day) != (self.remaining, self.day);
        self.remaining = remaining;
        self.day = day;
        changed
    }

    pub(crate) fn admit(&mut self, day: FatigueDay, entry: NonZeroU64) -> Result<(), FatigueError> {
        if self.consumed_entries.contains(&entry) {
            return Err(FatigueError::DuplicateEntry);
        }
        let (remaining, day) = self.normalized(day);
        let after = remaining
            .checked_sub(ORDINARY_ENTRY_COST)
            .ok_or(FatigueError::InsufficientFatigue)?;
        self.remaining = after;
        self.day = day;
        self.consumed_entries.insert(entry);
        Ok(())
    }
}
impl Character {
    pub fn fatigue(&self) -> Option<&FatigueState> {
        self.fatigue.as_ref()
    }
    /// 可信初始化/迁移，已有状态不能用该入口重新补满。
    pub fn initialize_fatigue(&mut self, state: FatigueState) -> Result<(), FatigueError> {
        if self.fatigue.is_some() {
            return Err(FatigueError::AlreadyInitialized);
        }
        self.fatigue = Some(state);
        Ok(())
    }
    pub fn refresh_fatigue(&mut self, day: FatigueDay) -> Result<bool, FatigueError> {
        Ok(self
            .fatigue
            .as_mut()
            .ok_or(FatigueError::Uninitialized)?
            .refresh(day))
    }
    pub fn admit_ordinary(
        &mut self,
        catalog: &OrdinaryDungeonCatalog,
        id: DungeonId,
        day: FatigueDay,
        entry: NonZeroU64,
    ) -> Result<(), FatigueError> {
        if !catalog.allows(id) {
            return Err(FatigueError::UnsupportedDungeon);
        }
        self.fatigue
            .as_mut()
            .ok_or(FatigueError::Uninitialized)?
            .admit(day, entry)
    }
}
