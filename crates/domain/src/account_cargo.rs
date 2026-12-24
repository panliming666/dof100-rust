//! 原版账号金库开通（C305）的限定纯领域合同。
//! 不包含登录、客户端协议、金库物品移动、点券或扩容。
use crate::{AccountId, Character};
use std::{error::Error, fmt};

pub const ACCOUNT_CARGO_OPEN_LEVEL: u8 = 60;
pub const ACCOUNT_CARGO_OPEN_GOLD: u64 = 100_000;
pub const ACCOUNT_CARGO_INITIAL_SLOTS: u16 = 1;

/// 仅表示本切片明确已核实的状态。不存在记录不等同于未开通；
/// 调用方须先确认这是已建立、明确未开通的合成账号。
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AccountCargoHeader {
    owner: AccountId,
    opened: bool,
}

impl AccountCargoHeader {
    pub fn known_uncreated(owner: AccountId) -> Self {
        Self {
            owner,
            opened: false,
        }
    }

    /// 从受信的持久化行恢复本限定合同的已知容量；未知、扩展容量均拒绝。
    /// 不验证账号身份，不写入或迁移数据。
    pub fn restore_known(owner: AccountId, capacity: u16) -> Option<Self> {
        match capacity {
            0 => Some(Self::known_uncreated(owner)),
            ACCOUNT_CARGO_INITIAL_SLOTS => Some(Self {
                owner,
                opened: true,
            }),
            _ => None,
        }
    }

    pub fn owner(self) -> AccountId {
        self.owner
    }

    pub fn capacity(self) -> u16 {
        if self.opened {
            ACCOUNT_CARGO_INITIAL_SLOTS
        } else {
            0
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
    if cargo.opened {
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
            opened: true,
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
}
