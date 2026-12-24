//! 原版账号金库开通及首次金币扩容（C305/C306）的限定纯领域合同。
//! 不包含登录、客户端协议、金库物品移动、点券或后续扩容。
use crate::{AccountId, Character};
use std::{error::Error, fmt};

pub const ACCOUNT_CARGO_OPEN_LEVEL: u8 = 60;
pub const ACCOUNT_CARGO_OPEN_GOLD: u64 = 100_000;
pub const ACCOUNT_CARGO_INITIAL_SLOTS: u16 = 1;
pub const ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS: u16 = 8;
pub const ACCOUNT_CARGO_FIRST_EXPANSION_GOLD: u64 = 2_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum KnownCapacity {
    Uncreated,
    Initial,
    FirstExpanded,
}

/// 仅表示本切片明确已核实的状态。不存在记录不等同于未开通；
/// 调用方须先确认这是已建立、明确未开通的合成账号。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoHeader {
    owner: AccountId,
    state: KnownCapacity,
}

impl AccountCargoHeader {
    pub fn known_uncreated(owner: AccountId) -> Self {
        Self {
            owner,
            state: KnownCapacity::Uncreated,
        }
    }

    /// 从受信的持久化行恢复本限定合同的已知容量；未知、扩展容量均拒绝。
    /// 不验证账号身份，不写入或迁移数据。
    pub fn restore_known(owner: AccountId, capacity: u16) -> Option<Self> {
        match capacity {
            0 => Some(Self::known_uncreated(owner)),
            ACCOUNT_CARGO_INITIAL_SLOTS => Some(Self {
                owner,
                state: KnownCapacity::Initial,
            }),
            _ => None,
        }
    }

    /// 新的独立首次扩容模型；旧 v1/v2 恢复接口仍只接受 0/1。
    /// 不推断实际仓库内容、账号归属或未知容量。
    pub fn restore_known_with_first_expansion(owner: AccountId, capacity: u16) -> Option<Self> {
        if capacity == ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS {
            Some(Self {
                owner,
                state: KnownCapacity::FirstExpanded,
            })
        } else {
            Self::restore_known(owner, capacity)
        }
    }

    pub fn owner(self) -> AccountId {
        self.owner
    }

    pub fn capacity(self) -> u16 {
        match self.state {
            KnownCapacity::Uncreated => 0,
            KnownCapacity::Initial => ACCOUNT_CARGO_INITIAL_SLOTS,
            KnownCapacity::FirstExpanded => ACCOUNT_CARGO_FIRST_EXPANSION_SLOTS,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargoError {
    WrongAccount,
    AlreadyOpened,
    LevelTooLow,
    GoldOutsideOriginalRange,
    InsufficientGold,
}

impl fmt::Display for AccountCargoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongAccount => "account cargo owner mismatch",
            Self::AlreadyOpened => "account cargo already opened",
            Self::LevelTooLow => "account cargo requires level 60",
            Self::GoldOutsideOriginalRange => "gold outside original signed 32-bit range",
            Self::InsufficientGold => "account cargo requires 100000 gold",
        })
    }
}
impl Error for AccountCargoError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountCargoOpenPlan {
    pub character: Character,
    pub cargo: AccountCargoHeader,
}

/// C# 500250b CharStore.AccountCargo.cs: level >=60、capacity 0->1、
/// 100000 gold。仅计算两份候选，不做 I/O 或身份认证。
pub fn plan_account_cargo_open(
    character: &Character,
    cargo: AccountCargoHeader,
) -> Result<AccountCargoOpenPlan, AccountCargoError> {
    if character.owner() != cargo.owner {
        return Err(AccountCargoError::WrongAccount);
    }
    if cargo.state != KnownCapacity::Uncreated {
        return Err(AccountCargoError::AlreadyOpened);
    }
    if character.level() < ACCOUNT_CARGO_OPEN_LEVEL {
        return Err(AccountCargoError::LevelTooLow);
    }
    // C# GetGold 读 Int32；超出原版域的合成角色不能静默截断/修复。
    if character.gold() > i32::MAX as u64 {
        return Err(AccountCargoError::GoldOutsideOriginalRange);
    }
    let mut paid = character.clone();
    paid.spend_gold(ACCOUNT_CARGO_OPEN_GOLD)
        .map_err(|_| AccountCargoError::InsufficientGold)?;
    Ok(AccountCargoOpenPlan {
        character: paid,
        cargo: AccountCargoHeader {
            state: KnownCapacity::Initial,
            ..cargo
        },
    })
}


#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AccountCargoExpansionError {
    WrongAccount,
    NotInitialCapacity,
    LevelTooLow,
    GoldOutsideOriginalRange,
    InsufficientGold,
}

impl fmt::Display for AccountCargoExpansionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongAccount => "account cargo owner mismatch",
            Self::NotInitialCapacity => "account cargo first expansion requires capacity 1",
            Self::LevelTooLow => "account cargo first expansion requires level 60",
            Self::GoldOutsideOriginalRange => "gold outside original signed 32-bit range",
            Self::InsufficientGold => "account cargo first expansion requires 2000000 gold",
        })
    }
}
impl Error for AccountCargoExpansionError {}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AccountCargoExpansionPlan {
    pub character: Character,
    pub cargo: AccountCargoHeader,
}

/// C# 2dfa51f CharStore.AccountCargo.cs: exactly 1->8, level >=60, 2000000 gold.
/// Caller separately verifies original Cera eligibility and account/role context.
/// No Cera field, cargo contents, I/O, or further expansion is invented here.
pub fn plan_account_cargo_first_expansion(
    character: &Character,
    cargo: AccountCargoHeader,
) -> Result<AccountCargoExpansionPlan, AccountCargoExpansionError> {
    use AccountCargoExpansionError as E;
    if character.owner() != cargo.owner {
        return Err(E::WrongAccount);
    }
    if cargo.state != KnownCapacity::Initial {
        return Err(E::NotInitialCapacity);
    }
    if character.level() < ACCOUNT_CARGO_OPEN_LEVEL {
        return Err(E::LevelTooLow);
    }
    if character.gold() > i32::MAX as u64 {
        return Err(E::GoldOutsideOriginalRange);
    }
    let mut paid = character.clone();
    paid.spend_gold(ACCOUNT_CARGO_FIRST_EXPANSION_GOLD)
        .map_err(|_| E::InsufficientGold)?;
    Ok(AccountCargoExpansionPlan {
        character: paid,
        cargo: AccountCargoHeader {
            state: KnownCapacity::FirstExpanded,
            ..cargo
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CharacterId;

    fn owner(n: u64) -> AccountId {
        AccountId::new(n).unwrap()
    }
    fn role(who: u64, level: u8, gold: u64) -> Character {
        Character::restore(
            CharacterId::new(1).unwrap(),
            owner(who),
            "合成".into(),
            level,
            gold,
        )
        .unwrap()
    }

    #[test]
    fn original_level_cost_capacity_and_gold_range() {
        let cargo = AccountCargoHeader::known_uncreated(owner(1));
        assert_eq!(cargo.capacity(), 0);
        assert_eq!(
            plan_account_cargo_open(&role(2, 60, 100000), cargo),
            Err(AccountCargoError::WrongAccount)
        );
        assert_eq!(
            plan_account_cargo_open(&role(1, 59, 100000), cargo),
            Err(AccountCargoError::LevelTooLow)
        );
        assert_eq!(
            plan_account_cargo_open(&role(1, 60, 99999), cargo),
            Err(AccountCargoError::InsufficientGold)
        );
        assert_eq!(
            plan_account_cargo_open(&role(1, 60, i32::MAX as u64 + 1), cargo),
            Err(AccountCargoError::GoldOutsideOriginalRange)
        );
        let role = role(1, 60, 100000);
        let next = plan_account_cargo_open(&role, cargo).unwrap();
        assert_eq!(next.character.gold(), 0);
        assert_eq!((next.cargo.owner(), next.cargo.capacity()), (owner(1), 1));
        assert_eq!((role.gold(), cargo.capacity()), (100000, 0));
        assert_eq!(
            plan_account_cargo_open(&role, next.cargo),
            Err(AccountCargoError::AlreadyOpened)
        );
    }

    #[test]
    fn persisted_header_restore_is_exact_for_known_capacities_only() {
        for capacity in [0, 1] {
            let restored = AccountCargoHeader::restore_known(owner(1), capacity).unwrap();
            assert_eq!(
                (restored.owner(), restored.capacity()),
                (owner(1), capacity)
            );
        }
        for invalid in [2, 8, u16::MAX] {
            assert_eq!(AccountCargoHeader::restore_known(owner(1), invalid), None);
        }
    }

    #[test]
    fn maximum_original_balance_is_preserved_exactly() {
        let role = role(1, 100, i32::MAX as u64);
        let next =
            plan_account_cargo_open(&role, AccountCargoHeader::known_uncreated(owner(1))).unwrap();
        assert_eq!(next.character.gold(), i32::MAX as u64 - 100_000);
        assert_eq!(next.character.level(), 100);
    }

    #[test]
    fn first_expansion_exact_cost_and_known_capacity_states() {
        use AccountCargoExpansionError as E;
        let uncreated = AccountCargoHeader::known_uncreated(owner(1));
        let initial = AccountCargoHeader::restore_known(owner(1), 1).unwrap();
        let expanded = AccountCargoHeader::restore_known_with_first_expansion(owner(1), 8).unwrap();
        for capacity in [0, 1, 8] {
            let header =
                AccountCargoHeader::restore_known_with_first_expansion(owner(1), capacity).unwrap();
            assert_eq!(header.capacity(), capacity);
        }
        for capacity in [2, 7, 9, 16, 24, 32, u16::MAX] {
            assert_eq!(
                AccountCargoHeader::restore_known_with_first_expansion(owner(1), capacity),
                None
            );
        }
        assert!(AccountCargoHeader::restore_known(owner(1), 8).is_none());
        assert_eq!(
            plan_account_cargo_first_expansion(&role(2, 60, 2_000_000), initial),
            Err(E::WrongAccount)
        );
        for header in [uncreated, expanded] {
            assert_eq!(
                plan_account_cargo_first_expansion(&role(1, 60, 2_000_000), header),
                Err(E::NotInitialCapacity)
            );
        }
        assert_eq!(
            plan_account_cargo_open(&role(1, 60, 2_000_000), expanded),
            Err(AccountCargoError::AlreadyOpened)
        );
        assert_eq!(
            plan_account_cargo_first_expansion(&role(1, 59, 2_000_000), initial),
            Err(E::LevelTooLow)
        );
        assert_eq!(
            plan_account_cargo_first_expansion(&role(1, 60, 1_999_999), initial),
            Err(E::InsufficientGold)
        );
        assert_eq!(
            plan_account_cargo_first_expansion(&role(1, 60, i32::MAX as u64 + 1), initial),
            Err(E::GoldOutsideOriginalRange)
        );
        for gold in [2_000_000, i32::MAX as u64] {
            let before = role(1, 60, gold);
            let result = plan_account_cargo_first_expansion(&before, initial).unwrap();
            assert_eq!(result.cargo, expanded);
            let mut expected = before.clone();
            expected.spend_gold(2_000_000).unwrap();
            assert_eq!(result.character, expected);
            assert_eq!(before.gold(), gold);
            assert_eq!(initial.capacity(), 1);
        }
    }
}
